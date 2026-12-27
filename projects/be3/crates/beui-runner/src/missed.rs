//! Watches the frames of each thing that moves, an animation or a scroll, for the ones its display
//! waited for in vain, so whoever saw it stutter can send the line that says by how much.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use beui_types::{Input, PenPhase, TouchId, TouchPhase};

use crate::intake::Incoming;

#[derive(Default)]
pub(crate) struct Missed {
    moving: Option<Moving>,
    fingers: BTreeSet<TouchId>,
    pen: bool,
    /// The first move of a finger the next frame takes in.
    dragged: Option<Instant>,
}

/// What moves now, from the first frame a finger is down in or that asked for one at the display's
/// next refresh, to the first with neither.
struct Moving {
    began: Instant,
    /// It asked for one at the display's next refresh.
    asked: bool,
    frames: u32,
    missed: u32,
    longest: Duration,
}

impl Missed {
    /// Whether a finger or a pen is down.
    pub(crate) fn touched(&self) -> bool {
        self.pen || !self.fingers.is_empty()
    }

    /// The next frame takes in `incoming`.
    pub(crate) fn takes(&mut self, incoming: &[Incoming]) {
        for incoming in incoming {
            let (Incoming::Input { input, at, .. } | Incoming::Layer { input, at, .. }) = incoming
            else {
                continue;
            };
            if let Input::Pen { phase, .. } = input {
                match phase {
                    PenPhase::Down(_) => self.pen = true,
                    PenPhase::Up(_) | PenPhase::Gone => self.pen = false,
                    PenPhase::Move => {}
                }
            }
            let Input::Touch { id, phase, .. } = input else {
                continue;
            };
            match phase {
                TouchPhase::Start => {
                    self.fingers.insert(*id);
                }
                TouchPhase::Move => self.dragged = self.dragged.or(*at),
                TouchPhase::End | TouchPhase::Cancel => {
                    self.fingers.remove(id);
                }
            }
        }
    }

    /// A frame that began at `began` took `took`, on a display that refreshes every `refresh`, and
    /// something still moves after it or not. Answers how many refreshes passed in vain since the
    /// frame before, and the line to log once what moved is still, with no finger on it, and missed
    /// frames. A finger's move is owed a frame from when it moved: one at rest misses none.
    pub(crate) fn frame(
        &mut self,
        began: Instant,
        took: Duration,
        refresh: Duration,
        moves: bool,
    ) -> (u32, Option<String>) {
        let dragged = self.dragged.take();
        let held = moves || !self.fingers.is_empty();
        let Some(moving) = &mut self.moving else {
            self.moving = held.then_some(Moving {
                began,
                asked: moves,
                frames: 1,
                missed: 0,
                longest: took,
            });
            return (0, None);
        };
        let owed = match (moving.asked, dragged) {
            (true, _) => moving.began,
            (false, Some(at)) => at.max(moving.began),
            (false, None) => began,
        };
        let since = began.saturating_duration_since(owed);
        let refreshes = (since.as_secs_f64() / refresh.as_secs_f64()).round() as u32;
        moving.began = began;
        moving.asked = moves;
        moving.frames += 1;
        let vain = refreshes.saturating_sub(1);
        moving.missed += vain;
        moving.longest = moving.longest.max(took);
        if held {
            return (vain, None);
        }
        let Moving {
            frames,
            missed,
            longest,
            ..
        } = *moving;
        self.moving = None;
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
        self.moving = None;
    }
}

#[cfg(test)]
mod tests;
