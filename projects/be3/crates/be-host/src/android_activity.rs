//! Calls into the activity be-host runs in (`MainActivity`), from any of its threads. A thread
//! Rust started has only the system's class loader, so its class is not found by name.

use std::sync::{Mutex, PoisonError};

use jni::{jni_sig, jni_str};

/// Logs what be-host waits for before it shows anything, where it changed, so a screen that stays
/// black has its cause in the log.
pub(crate) fn waits_for(what: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if *last != what {
        eprintln!("be-host: waiting for {what}");
        what.clone_into(&mut last);
    }
}

/// Tells the activity the root's first frame shows something, so its splash screen goes
/// (`MainActivity.rootShown`), and the log, where scripts/android-emulator waits for it.
pub(crate) fn root_shown() {
    eprintln!("be-host: the root shows");
    let told = beui_host_window::on_activity(|env, activity| {
        env.call_method(activity, jni_str!("rootShown"), jni_sig!("()V"), &[])?;
        Ok(())
    });
    if let Err(error) = told {
        eprintln!("be-host: the splash screen was not told the root shows: {error}");
    }
}
