//! Whether the runner may run a frame ahead of its redraw.
//!
//! The runner runs a frame as soon as input arrives (`about_to_wait`) and presents it at the
//! window's next redraw. A frame is the program's whole update: be-host steps its root and asks
//! its apps to draw, and waits for them. Until that frame is presented, input that arrives is
//! left for the redraw, which runs a frame for it first: running one per event instead does the
//! program's and the apps' work again for frames nobody sees, and on Windows, where a redraw
//! (`WM_PAINT`) comes only once the message queue is empty, a mouse reporting every millisecond
//! kept the queue full of moves and the present waiting behind frames run for each.

use std::time::{Duration, Instant};

/// How long a frame run ahead holds the next back while its redraw does not come: a window the
/// system does not draw (minimised, or covered on some systems) gets no redraw, and its input is
/// still taken in this often.
pub(crate) const REDRAW_WAIT: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(crate) struct Presents {
    /// When the frame run ahead of the redraw was run, while that redraw has not come.
    ahead: Option<Instant>,
}

impl Presents {
    /// A frame was run at `at` and its redraw asked for.
    pub(crate) fn ran_ahead(&mut self, at: Instant) {
        self.ahead = Some(at);
    }

    /// The redraw came, which runs a frame for any input since and presents.
    pub(crate) fn redrawn(&mut self) {
        self.ahead = None;
    }

    /// Whether a frame may run at `now` ahead of the redraw.
    pub(crate) fn may_run(&self, now: Instant) -> bool {
        self.held_until().is_none_or(|until| now >= until)
    }

    /// Until when a frame run ahead holds the next back, if one does.
    pub(crate) fn held_until(&self) -> Option<Instant> {
        self.ahead.map(|at| at + REDRAW_WAIT)
    }
}

/// Whether a redraw at `now` runs a frame before presenting: unless the frame run ahead
/// (`prepared`) is still current, which it is not once input arrived or an update came due
/// (`next_update`) while the redraw was held back: a timer that came due then is drawn in this
/// redraw, not a whole redraw later.
pub(crate) fn redraw_runs_frame(
    prepared: bool,
    has_events: bool,
    next_update: Option<Instant>,
    now: Instant,
) -> bool {
    !prepared || has_events || next_update.is_some_and(|due| due <= now)
}
