//! Calls into the activity be-host runs in (`MainActivity`), from any of its threads. A thread
//! Rust started has only the system's class loader, so its class is not found by name.

use std::sync::{Mutex, PoisonError};

/// Logs what be-host waits for before it shows what the root opened, where it changed, so a screen
/// that stays empty has its cause in the log.
pub(crate) fn waits_for(what: &str) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if *last != what {
        eprintln!("be-host: waiting for {what}");
        what.clone_into(&mut last);
    }
}

/// Logs that the root shows what it opened, once each time the app comes to the front:
/// scripts/android-emulator waits for it.
pub(crate) fn shows() {
    eprintln!("be-host: the root shows");
}
