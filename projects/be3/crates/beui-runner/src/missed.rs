//! Watches the frames of each thing that moves, an animation or a scroll, for the ones its display
//! waited for in vain, so whoever saw it stutter can send the line that says by how much.

use std::time::{Duration, Instant};

/// What moves now, from the first frame that asked for one at the display's next refresh to the
/// first that did not.
#[derive(Default)]
pub(crate) struct Missed(Option<Moving>);

struct Moving {
    began: Instant,
    frames: u32,
    missed: u32,
    longest: Duration,
}

impl Missed {
    /// A frame that began at `began` took `took`, on a display that refreshes every `refresh`, and
    /// something still moves after it or not. Answers how many refreshes passed in vain since the
    /// frame before, and the line to log once what moved is still and missed frames.
    pub(crate) fn frame(
        &mut self,
        began: Instant,
        took: Duration,
        refresh: Duration,
        moves: bool,
    ) -> (u32, Option<String>) {
        let Some(moving) = &mut self.0 else {
            self.0 = moves.then_some(Moving {
                began,
                frames: 1,
                missed: 0,
                longest: took,
            });
            return (0, None);
        };
        let since = began.saturating_duration_since(moving.began);
        let refreshes = (since.as_secs_f64() / refresh.as_secs_f64()).round() as u32;
        moving.began = began;
        moving.frames += 1;
        let vain = refreshes.saturating_sub(1);
        moving.missed += vain;
        moving.longest = moving.longest.max(took);
        if moves {
            return (vain, None);
        }
        let Moving {
            frames,
            missed,
            longest,
            ..
        } = *moving;
        self.0 = None;
        let line = (missed > 0).then(|| {
            format!(
                "beui: {frames} frames one after another missed {missed} refreshes at {:.0} Hz, the longest took {:.1} ms",
                1.0 / refresh.as_secs_f64(),
                longest.as_secs_f64() * 1000.0,
            )
        });
        (vain, line)
    }

    /// The window is out of sight, where nothing is late.
    pub(crate) fn hidden(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests;
