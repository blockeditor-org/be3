//! What a step costs its thread, which a machine busy with other work does not lengthen as it
//! does the wall time, and the core it ran on.

use std::time::Duration;

/// The CPU time the calling thread has used.
#[cfg(unix)]
pub fn thread_time() -> Duration {
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // clock_gettime fills the time it is handed, which is read only once it answered 0.
    // unsafe(ffi)
    let time = unsafe {
        let read = libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, time.as_mut_ptr());
        assert_eq!(read, 0, "a thread reads its own CPU time");
        time.assume_init()
    };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// Windows counts a thread's CPU time only in clock ticks of about 16 ms, longer than most
/// steps, so there it is the wall time.
#[cfg(not(unix))]
pub fn thread_time() -> Duration {
    static STARTED: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    STARTED.elapsed()
}

/// The core the calling thread runs on, by the number the system gives it.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn thread_core() -> Option<u16> {
    // The C library's own, which reads nothing it is handed.
    // unsafe(ffi)
    unsafe extern "C" {
        safe fn sched_getcpu() -> std::ffi::c_int;
    }
    u16::try_from(sched_getcpu()).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub fn thread_core() -> Option<u16> {
    None
}
