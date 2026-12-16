use horizon_client::discord_presence::{Dimension, Play, Status};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    sync::{Mutex, OnceLock},
};

const RTLD_NOW: i32 = 2;
type Start = unsafe extern "C" fn();
type Update = unsafe extern "C" fn(*const c_char, *const c_char);
type Stop = unsafe extern "C" fn();

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

struct Plugin {
    _handle: usize,
    start: Start,
    update: Update,
    stop: Stop,
}

static PLUGIN: OnceLock<Option<Plugin>> = OnceLock::new();
static ENGINE_ACTIVITY_READY: OnceLock<bool> = OnceLock::new();
static LAST_ACTIVITY: Mutex<Option<(String, String)>> = Mutex::new(None);

fn plugin() -> Option<&'static Plugin> {
    PLUGIN
        .get_or_init(|| unsafe {
            let handle = dlopen(c"libhorizon_android_discord.so".as_ptr(), RTLD_NOW);
            if handle.is_null() {
                log::warn!("Discord Rich Presence unavailable: {}", dl_error());
                return None;
            }

            let start = dlsym(handle, c"horizon_discord_start".as_ptr());
            let update = dlsym(handle, c"horizon_discord_update".as_ptr());
            let stop = dlsym(handle, c"horizon_discord_stop".as_ptr());
            if start.is_null() || update.is_null() || stop.is_null() {
                log::warn!("Discord Rich Presence plugin is missing required functions");
                return None;
            }
            Some(Plugin {
                _handle: handle as usize,
                start: std::mem::transmute::<*mut c_void, Start>(start),
                update: std::mem::transmute::<*mut c_void, Update>(update),
                stop: std::mem::transmute::<*mut c_void, Stop>(stop),
            })
        })
        .as_ref()
}

fn dl_error() -> String {
    unsafe {
        let error = dlerror();
        if error.is_null() {
            "unknown dynamic loader error".into()
        } else {
            CStr::from_ptr(error).to_string_lossy().into_owned()
        }
    }
}

fn set_engine_activity() -> Result<(), String> {
    crate::APP.with(|slot| {
        let slot = slot.borrow();
        let app = slot.as_ref().ok_or("Android activity is not available")?;
        let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }
            .map_err(|error| error.to_string())?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|error| error.to_string())?;
        env.with_local_frame(16, |env| -> jni::errors::Result<()> {
            let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr().cast()) };
            env.call_static_method(
                "dev/horizon/android/HorizonActivity",
                "initializeDiscordActivity",
                "(Landroid/app/Activity;)V",
                &[jni::objects::JValue::Object(&activity)],
            )?;
            Ok(())
        })
        .map_err(|error| {
            let _ = env.exception_clear();
            error.to_string()
        })
    })
}

pub fn set(status: Status) {
    let (details, state) = match status {
        Status::Off | Status::Menus => {
            stop();
            return;
        }
        Status::World {
            play,
            dimension,
            mode,
        } => {
            let details = match play {
                Play::Singleplayer => "Playing singleplayer".to_owned(),
                Play::Multiplayer => "Playing multiplayer".to_owned(),
                Play::Hosting { players } => format!("Hosting a world - {players} players"),
            };
            let dimension = match dimension {
                Dimension::Overworld => "Overworld",
                Dimension::Nether => "Nether",
                Dimension::End => "The End",
            };
            (details, format!("{dimension} - {mode:?}"))
        }
    };

    let mut last = LAST_ACTIVITY
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if last
        .as_ref()
        .is_some_and(|(old_details, old_state)| old_details == &details && old_state == &state)
    {
        return;
    }
    let Some(plugin) = plugin() else {
        return;
    };
    if !*ENGINE_ACTIVITY_READY.get_or_init(|| match set_engine_activity() {
        Ok(()) => true,
        Err(error) => {
            log::warn!("Discord Rich Presence could not initialize: {error}");
            false
        }
    }) {
        return;
    }
    unsafe {
        let details = CString::new(details).expect("Discord details contain no NUL bytes");
        let state = CString::new(state).expect("Discord state contains no NUL bytes");
        (plugin.update)(details.as_ptr(), state.as_ptr());
        (plugin.start)();
    }
    *last = Some((
        details.to_string_lossy().into_owned(),
        state.to_string_lossy().into_owned(),
    ));
}

pub fn stop() {
    let mut last = LAST_ACTIVITY
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let Some(Some(plugin)) = PLUGIN.get() else {
        *last = None;
        return;
    };
    unsafe { (plugin.stop)() };
    *last = None;
}
