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

    /// When the last frame started: while a frame run ahead waits, that frame.
    pub(crate) fn last_started(&self) -> Option<Instant> {
        self.started
    }

    /// Until when a frame run ahead holds the next back, if one does.
    pub(crate) fn held_until(&self) -> Option<Instant> {
        self.ahead.map(|at| at + REDRAW_WAIT)
    }
}

/// Whether a redraw at `now` runs a frame before presenting: unless the frame run ahead
/// (`prepared`, which ran at `ran`) is still current, which it is not once input arrived or a
/// timer came due (`next_update`) while the redraw was held back: a caret's blink due then is
/// drawn in this redraw, not a whole redraw later. An update due within a `refresh` of the frame
/// run ahead is not such a timer: an animation asks for its next frame at once or a refresh on,
/// and the frame this redraw presents is that frame, which a second would only replace.
pub(crate) fn redraw_runs_frame(
    prepared: bool,
    has_events: bool,
    next_update: Option<Instant>,
    (ran, refresh): (Option<Instant>, Option<Duration>),
    now: Instant,
) -> bool {
    let animating =
        |due: Instant| ran.is_some_and(|ran| due <= ran + refresh.unwrap_or(Duration::ZERO));
    !prepared || has_events || next_update.is_some_and(|due| due <= now && !animating(due))
}

/// When the next frame is due, asked for `wait` after now by one that began at `began`. One that
/// shows nothing gets no redraw to hold the next back, so what animates out of sight runs once a
/// `refresh`, and not as fast as the program answers.
pub(crate) fn next_frame(
    wait: Duration,
    shows: bool,
    (began, refresh): (Instant, Duration),
    now: Instant,
) -> Option<Instant> {
    let due = now.checked_add(wait)?;
    match shows {
        true => Some(due),
        false => Some(due.max(began + refresh)),
    }
}
