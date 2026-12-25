//! How much of the processor the system gives a thread before others, as its nice value.
//!
//! A thread starts with that of the thread that started it. On Android the first is the app's main
//! one, which the system puts before others while the app shows, so every thread of an app is: those
//! a frame waits on keep that, and each other says as it starts that it goes behind them. Only Linux
//! and Android set it a thread at a time: elsewhere nothing changes.

/// The calling thread goes behind those a frame waits on: something else waits for it, such as an
/// app that opens.
pub fn normal() {
    set(0);
}

/// The calling thread runs when little else wants to: nobody waits for it.
pub fn background() {
    set(10);
}

/// The nice value of `thread`, one of this process' by the system's id (`thread`), where the system
/// has one for each: the lower, the sooner it runs.
pub fn nice(thread: i32) -> Option<i32> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // unsafe(ffi)
    return Some(unsafe { libc::getpriority(libc::PRIO_PROCESS as _, thread.cast_unsigned()) });
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let _ = thread;
        None
    }
}

/// The system's id of the calling thread, on Linux and Android.
pub fn thread() -> Option<i32> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // unsafe(ffi)
    return Some(unsafe { libc::gettid() });
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    None
}

fn set(nice: i32) {
    // Refused where it would raise a thread the person started low, which then stays there.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // unsafe(ffi)
    let _ = unsafe { libc::setpriority(libc::PRIO_PROCESS as _, 0, nice) };
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let _ = nice;
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
