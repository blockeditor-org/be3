//! Windows' timer resolution, raised to 1 ms while the event loop runs.
//!
//! A timed wait on Windows (a condition variable's timeout, a channel's `recv_timeout`, a
//! message wait) ends on the system's timer tick, 15.6 ms unless a process asks for a finer one.
//! A frame waits on such timeouts: be-host's root waits for its apps until the frame's deadline,
//! and an app that misses it held the window's thread up to a tick past the deadline, past the
//! display's next refresh. Since Windows 10 2004 the resolution a process asks for applies to that
//! process alone.

// unsafe(ffi)
#[link(name = "winmm", kind = "raw-dylib")]
unsafe extern "system" {
    fn timeBeginPeriod(period: u32) -> u32;
    fn timeEndPeriod(period: u32) -> u32;
}

/// Keeps the timer at 1 ms while held.
pub(crate) struct FineTimer;

impl FineTimer {
    pub(crate) fn hold() -> Self {
        // unsafe(ffi)
        unsafe {
            timeBeginPeriod(1);
        }
        Self
    }
}

impl Drop for FineTimer {
    fn drop(&mut self) {
        // unsafe(ffi)
        unsafe {
            timeEndPeriod(1);
        }
    }
}
