//! Android native-library handoff for version-pinned native-mod builds.
#![cfg(target_os = "android")]

use std::{
    ffi::{CString, c_char, c_int, c_void},
    os::unix::ffi::OsStringExt,
    sync::atomic::{AtomicBool, Ordering},
};

static FIRST_FRAME_NOTIFIED: AtomicBool = AtomicBool::new(false);

const RTLD_NOW: c_int = 2;

unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn ANativeActivity_onCreate(
        activity: *mut c_void,
        saved_state: *mut c_void,
        saved_state_size: usize,
    );
}

/// Called by Android's NativeActivity loader (manifest android.app.func_name).
/// If Java selected a validated native build before super.onCreate, delegate the
/// activity creation to that library's ANativeActivity_onCreate. Otherwise use
/// the APK-bundled android-activity entry point.
pub unsafe fn on_create(activity: *mut c_void, saved: *mut c_void, saved_size: usize) {
    if let Some(raw_path) = std::env::var_os("HORIZON_GAME_LIBRARY")
        && let path = std::path::PathBuf::from(&raw_path)
        && std::fs::symlink_metadata(&path)
            .is_ok_and(|meta| meta.is_file() && !meta.file_type().is_symlink())
        && path.to_str().is_some_and(|value| {
            value.contains("/files/native/")
                && value.ends_with("/libhorizon_android.so")
                && !value.contains("..")
        })
        && let Ok(path_c) = CString::new(raw_path.into_vec())
    {
        let handle = unsafe { dlopen(path_c.as_ptr(), RTLD_NOW) };
        if !handle.is_null() {
            let symbol = unsafe { dlsym(handle, c"ANativeActivity_onCreate".as_ptr()) };
            if !symbol.is_null()
                && symbol as usize != ANativeActivity_onCreate as *const () as usize
            {
                let entry: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) =
                    unsafe { std::mem::transmute(symbol) };
                unsafe { entry(activity, saved, saved_size) };
                return;
            }
        }
    }

    unsafe { ANativeActivity_onCreate(activity, saved, saved_size) };
}


/// Notify Android after the renderer successfully presents its first frame.
pub fn first_frame_shown() {
    if FIRST_FRAME_NOTIFIED.swap(true, Ordering::Relaxed) { return; }
    let _ = crate::platform::with_context(|env, activity| {
        env.call_method(activity, "firstFrame", "()V", &[])?;
        Ok(())
    });
}
