//! Which be-host a thread works for: be-host keeps what is the whole host's (its notices, its
//! panics, its wakers, the instances it granted the platform) by it, so several run in one
//! process apart, a thread each (a test's devices, projects/be3/guides/testing_a_gui.md). The process's own
//! be-host is `PROCESS`, as every thread is until it `enter`s another: a test's in-process host
//! (be-host's `testing`) enters one of its own on its thread. A thread a host spawns works for
//! `PROCESS` unless it enters its host's.

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

/// The process's own be-host, which every thread works for until it enters another.
pub const PROCESS: u64 = 0;

thread_local! {
    static CURRENT: Cell<u64> = const { Cell::new(PROCESS) };
}

static NEXT: AtomicU64 = AtomicU64::new(PROCESS + 1);

/// The be-host this thread works for.
pub fn current() -> u64 {
    CURRENT.with(Cell::get)
}

/// A be-host of its own for a test to run beside the process's, apart from every other.
pub fn fresh() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Has this thread work for the be-host `shell` from now on.
pub fn enter(shell: u64) {
    CURRENT.with(|current| current.set(shell));
}
