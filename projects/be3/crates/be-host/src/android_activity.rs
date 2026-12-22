//! Calls into the activity be-host runs in (`MainActivity`), from any of its threads. A thread
//! Rust started has only the system's class loader, so its class is not found by name.

use jni::{jni_sig, jni_str};

/// Tells the activity the root's first frame shows something, so its splash screen goes
/// (`MainActivity.rootShown`).
pub(crate) fn root_shown() {
    let told = beui_host_window::on_activity(|env, activity| {
        env.call_method(activity, jni_str!("rootShown"), jni_sig!("()V"), &[])?;
        Ok(())
    });
    if let Err(error) = told {
        eprintln!("be-host: the splash screen was not told the root shows: {error}");
    }
}
