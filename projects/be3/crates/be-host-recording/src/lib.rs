//! be-host with be-host-recorder in it (projects/be3/guides/apps/runtime.md, Reports), which every
//! native build but a deployed one runs in be-host's place: be-host knows only
//! `be_host_root::keeper`, so a deployed one holds nothing of the recorder.
#![cfg(not(target_arch = "wasm32"))]

/// Has the be-host this process runs keep reports.
fn keep() {
    be_host_root::keeper::keep_with(be_host_recorder::Reports::open);
}

#[cfg(not(target_os = "android"))]
pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    keep();
    be_host::main()
}

/// Android loads this library in place of be-host's, whose entries it exports (`android_main` and
/// what its Java calls), and calls this before any of them.
#[cfg(target_os = "android")]
// unsafe(ffi)
#[unsafe(no_mangle)]
extern "system" fn JNI_OnLoad(
    _vm: *mut jni::sys::JavaVM,
    _reserved: *mut std::ffi::c_void,
) -> jni::sys::jint {
    // Names it, so that it is linked.
    let _ = be_host::nanos;
    keep();
    jni::sys::JNI_VERSION_1_6
}
