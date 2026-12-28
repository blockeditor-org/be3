//! The time between two frames of the window: what the root may be stepped in while the display has yet
//! to refresh.

use std::time::{Duration, Instant};

use beui::native::FrameTiming;

/// The most of the time between two frames the root is stepped for, whatever wakes it: what is left
/// waits for the next frame.
pub(super) const BUDGET: Duration = Duration::from_millis(4);

/// What is left of the time between a frame and the display's next refresh, when the next may come.
#[derive(Debug, PartialEq)]
pub(super) struct Between {
    /// When the next frame is due, less what the root's frame usually takes.
    until: Instant,
    left: Duration,
}

impl Between {
    /// After `frame`, on a display that refreshes every `refresh`, of a root that usually steps for
    /// `work` in one. The next refresh follows the one the frame began for, where the platform says
    /// when that was.
    pub(super) fn after(frame: &FrameTiming, refresh: Duration, work: Duration) -> Self {
        let began = frame
            .refreshed
            .map_or(frame.started, |refreshed| refreshed.at);
        Self {
            until: began + refresh.saturating_sub(work),
            left: BUDGET,
        }
    }

    /// Until when the root may be stepped from `now` on; none once the budget is spent or the next
    /// refresh is too near or past.
    pub(super) fn until(&self, now: Instant) -> Option<Instant> {
        let until = self.until.min(now + self.left);
        (until > now).then_some(until)
    }

    /// The root was stepped for `took`.
    pub(super) fn spend(&mut self, took: Duration) {
        self.left = self.left.saturating_sub(took);
    }
}
