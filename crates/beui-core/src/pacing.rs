//! How a context's frames are paced and held: whether its window is seen, the display's refresh
//! interval, when the next present and the last prepared frame are, and what a driver holds
//! back (`drive hurry`, `drive present late`, `drive hold`). `Context` reads the driver's
//! holds only while automated.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

pub(crate) struct Pacing {
    pub(crate) seen: Cell<bool>,
    pub(crate) refresh_interval: Cell<Option<Duration>>,
    pub(crate) next_present: Cell<Option<Instant>>,
    pub(crate) prepared: Cell<Option<Instant>>,
    /// A driver asked for frames at the display's pace, not as fast as they settle.
    pub(crate) unhurried: Cell<bool>,
    pub(crate) presents_late: Cell<bool>,
    /// The program of its own whose messages a driver holds back.
    pub(crate) held: RefCell<Option<String>>,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            seen: Cell::new(true),
            refresh_interval: Cell::new(None),
            next_present: Cell::new(None),
            prepared: Cell::new(None),
            unhurried: Cell::new(false),
            presents_late: Cell::new(false),
            held: RefCell::new(None),
        }
    }
}
