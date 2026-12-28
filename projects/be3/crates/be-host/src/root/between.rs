//! The time between two frames of the window: what the root may be stepped in while the next frame
//! waits for the display.

use std::time::{Duration, Instant};

/// The most of the time between two frames the root is stepped for, whatever wakes it: what is left
/// waits for the next frame.
pub(super) const BUDGET: Duration = Duration::from_millis(4);

/// What is left of the time between a frame and the refresh of the display after it, when the next may
/// come.
#[derive(Debug, PartialEq)]
pub(super) struct Between {
    /// When the next frame is due, less what the root's frame usually takes.
    until: Instant,
    left: Duration,
}

impl Between {
    /// After a frame that began at `began`, on a display that refreshes every `refresh`, of a root
    /// that usually steps for `work` in one.
    pub(super) fn after(began: Instant, refresh: Duration, work: Duration) -> Self {
        Self {
            until: began + refresh.saturating_sub(work),
            left: BUDGET,
        }
    }

    /// Until when the root may be stepped from `now` on; none once the budget is spent or the next
    /// frame is too near. A frame that never came leaves none either: its time went by.
    pub(super) fn until(&self, now: Instant) -> Option<Instant> {
        let until = self.until.min(now + self.left);
        (until > now).then_some(until)
    }

    /// The root was stepped for `took`.
    pub(super) fn spend(&mut self, took: Duration) {
        self.left = self.left.saturating_sub(took);
    }
}
