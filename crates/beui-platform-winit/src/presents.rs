//! Whether the runner may run a frame ahead of its redraw.
//!
//! The runner runs a frame as soon as input arrives (`about_to_wait`) and presents it at the
//! window's next redraw. A frame is the program's whole update: be-host steps its root and asks
//! its apps to draw, and waits for them. Until that frame is presented, input that arrives is
//! left for the redraw, which runs a frame for it first: running one per event instead does the
//! program's and the apps' work again for frames nobody sees, and on Windows, where a redraw
//! (`WM_PAINT`) comes only once the message queue is empty, a mouse reporting every millisecond
//! kept the queue full of moves and the present waiting behind frames run for each.
//!
//! A frame for a wake alone (another thread has something for the program: an app's answer, the
//! block store's change) starts no sooner than a refresh after the last frame started, so the
//! wakes of a chain of threads that land within one refresh (a keystroke's edit reaching the
//! block store, its publish, the apps redrawing a title) share one frame rather than each
//! running the program's whole frame. With one frame in flight, one started sooner presents no
//! sooner after a frame that presented. Input is never held back this way.

use std::time::{Duration, Instant};

/// How long a frame run ahead holds the next back while its redraw does not come: a window the
/// system does not draw (minimised, or covered on some systems) gets no redraw, and its input is
/// still taken in this often.
pub(crate) const REDRAW_WAIT: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(crate) struct Presents {
    /// When the frame run ahead of the redraw was run, while that redraw has not come.
    ahead: Option<Instant>,
    /// When the last frame started.
    started: Option<Instant>,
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

    /// A frame started at `at`.
    pub(crate) fn started(&mut self, at: Instant) {
        self.started = Some(at);
    }

    /// When a frame for a wake at `now` may start, on a display refreshing every `refresh`.
    pub(crate) fn wake_at(&self, now: Instant, refresh: Option<Duration>) -> Instant {
        match (self.started, refresh) {
            (Some(started), Some(refresh)) => now.max(started + refresh),
            _ => now,
        }
    }

    /// Until when a frame run ahead holds the next back, if one does.
    pub(crate) fn held_until(&self) -> Option<Instant> {
        self.ahead.map(|at| at + REDRAW_WAIT)
    }
}
