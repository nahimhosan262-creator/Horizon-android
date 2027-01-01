//! Android cdylib entry points, including the native-mod library handoff.
#![cfg(target_os = "android")]

include!("android_main.rs");

/// AndroidManifest.xml's android.app.func_name entry. Keep the existing
/// android-activity entry point as the fallback when no native build is selected.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn horizon_on_create(
    activity: *mut std::ffi::c_void,
    saved: *mut std::ffi::c_void,
    saved_size: usize,
) {
    unsafe { crate::android::on_create(activity, saved, saved_size) }
}
