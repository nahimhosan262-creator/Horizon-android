use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const APP_ID: u64 = 1575461003578052648;

unsafe extern "C" {
    fn horizon_discord_init(app_id: u64);
    fn horizon_discord_update();
    fn horizon_discord_callbacks();
    fn horizon_discord_clear();
}

static STOP: AtomicBool = AtomicBool::new(false);
static WORKER: OnceLock<Mutex<Option<JoinHandle<()>>>> = OnceLock::new();

pub fn start() {
    let worker = WORKER.get_or_init(|| Mutex::new(None));
    let Ok(mut slot) = worker.lock() else { return };
    if slot.is_some() {
        return;
    }

    STOP.store(false, Ordering::SeqCst);
    *slot = Some(thread::spawn(|| {
        unsafe {
            horizon_discord_init(APP_ID);
            horizon_discord_update();
        }

        while !STOP.load(Ordering::SeqCst) {
            unsafe { horizon_discord_callbacks() };
            thread::sleep(Duration::from_millis(100));
        }

        unsafe { horizon_discord_clear() };
    }));
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
    if let Some(worker) = WORKER.get() {
        if let Ok(mut slot) = worker.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }
}
