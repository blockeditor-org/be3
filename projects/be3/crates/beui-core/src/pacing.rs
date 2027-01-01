//! How a context's frames are paced to its display: whether its window is seen, the display's
//! refresh interval, and when the next present and the last prepared frame are. What a driver
//! holds back is `Context::drive`'s.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// A context's pacing (`Context::pacing`).
pub(crate) struct PacingState {
    pub(crate) seen: Cell<bool>,
    pub(crate) refresh_interval: Cell<Option<Duration>>,
    pub(crate) next_present: Cell<Option<Instant>>,
    pub(crate) prepared: Cell<Option<Instant>>,
    pub(crate) shown: Cell<Option<Instant>>,
}

impl Default for PacingState {
    fn default() -> Self {
        Self {
            seen: Cell::new(true),
            refresh_interval: Cell::new(None),
            next_present: Cell::new(None),
            prepared: Cell::new(None),
            shown: Cell::new(None),
        }
    }
}

impl PacingState {
    pub(crate) fn set_seen(&self, seen: bool) {
        self.seen.set(seen);
    }

    pub(crate) fn seen(&self) -> bool {
        self.seen.get()
    }

    pub(crate) fn set_refresh_interval(&self, interval: Option<Duration>) {
        self.refresh_interval.set(interval);
    }

    pub(crate) fn refresh_interval(&self) -> Option<Duration> {
        self.refresh_interval.get()
    }

    pub(crate) fn set_next_present(&self, at: Option<Instant>) {
        self.next_present.set(at);
    }

    pub(crate) fn next_present(&self) -> Option<Instant> {
        self.next_present.get()
    }

    pub(crate) fn note_prepared(&self, at: Instant) {
        self.prepared.set(Some(at));
    }

    pub(crate) fn last_prepared(&self) -> Option<Instant> {
        self.prepared.get()
    }
}
