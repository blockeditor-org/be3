//! Work done a few milliseconds a step.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// How long work goes on before the step it is in ends: a guest's steps hold up all else it
/// serves, on a phone's slowest core too.
const STEP: Duration = Duration::from_millis(4);

/// Paces work that may go on for as long as there is any.
pub(crate) struct Pace(Cell<Instant>);

impl Pace {
    pub(crate) fn new() -> Self {
        Self(Cell::new(Instant::now()))
    }

    /// Whether the work has held its step for long enough.
    pub(crate) fn over(&self) -> bool {
        self.0.get().elapsed() >= STEP
    }

    /// Lets the step end once the work has held it for long enough, and goes on in the next.
    pub(crate) async fn pause(&self) {
        if self.over() {
            crate::platform::next_step().await;
            self.0.set(Instant::now());
        }
    }
}
