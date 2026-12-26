//! How much of the processor the system gives a thread before others, as its nice value.
//!
//! A thread starts with that of the thread that started it. On Android the first is the app's main
//! one, which the system puts before others while the app shows, so every thread of an app is: those
//! a frame waits on keep that, and each other says as it starts that it goes behind them. Only Linux
//! and Android set it a thread at a time: elsewhere nothing changes.

/// The calling thread goes behind those a frame waits on: something else waits for it, such as an
/// app that opens.
pub fn normal() {
    behind(0);
}

/// The calling thread runs when little else wants to: nobody waits for it.
pub fn background() {
    behind(10);
}

/// Runs `start` with the calling thread at `normal`, so that the threads it starts are, and puts the
/// thread back. Only on Android, the one system that puts the thread before others: where it wouldn't
/// let it back there (`RLIMIT_NICE`), `start` runs as the thread is.
pub fn starting_normal<T>(start: impl FnOnce() -> T) -> T {
    #[cfg(target_os = "android")]
    {
        struct Back(i32);
        impl Drop for Back {
            fn drop(&mut self) {
                set(self.0);
            }
        }
        let own = thread().and_then(nice);
        let _back = own.filter(|own| *own < 0 && may_take(*own)).map(|own| {
            set(0);
            Back(own)
        });
        start()
    }
    #[cfg(not(target_os = "android"))]
    start()
}

/// Whether the system lets a thread of this process take the nice value `nice`.
#[cfg(target_os = "android")]
fn may_take(nice: i32) -> bool {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // unsafe(ffi)
    let said = unsafe { libc::getrlimit(libc::RLIMIT_NICE, &mut limit) } == 0;
    // It counts from 1, for a nice value of 19, to 40, for one of -20.
    said && libc::rlim_t::try_from(20 - nice).is_ok_and(|asked| asked <= limit.rlim_cur)
}

/// The nice value of `thread`, one of this process' by the system's id (`thread`), where the system
/// has one for each and it still runs: the lower, the sooner it runs.
pub fn nice(thread: i32) -> Option<i32> {
    // A thread that ended reads as -1, which is a nice value too.
    // unsafe(ffi)
    #[cfg(any(target_os = "linux", target_os = "android"))]
    return runs(thread)
        .then(|| unsafe { libc::getpriority(libc::PRIO_PROCESS as _, thread.cast_unsigned()) });
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let _ = thread;
        None
    }
}

/// Whether `thread` (`thread`), one of this process', has yet to end, on Linux and Android.
pub fn runs(thread: i32) -> bool {
    std::path::Path::new(&format!("/proc/self/task/{thread}")).exists()
}

/// The system's id of the calling thread, on Linux and Android.
pub fn thread() -> Option<i32> {
    // unsafe(ffi)
    #[cfg(any(target_os = "linux", target_os = "android"))]
    return Some(unsafe { libc::gettid() });
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    None
}

/// Puts the calling thread at `least`, or leaves it where it is further behind: a program the person
/// started low stays there.
fn behind(least: i32) {
    if thread().and_then(nice).is_some_and(|own| own < least) {
        set(least);
    }
}

fn set(nice: i32) {
    // unsafe(ffi)
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let _ = unsafe { libc::setpriority(libc::PRIO_PROCESS as _, 0, nice) };
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let _ = nice;
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
