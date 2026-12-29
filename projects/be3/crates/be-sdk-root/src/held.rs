//! What an app draws and the root places changes its place with its picture: what lies over its
//! placer keeps the place its picture was drawn for until the app drew it at the size its new
//! place asks for, so no frame shows the one with the other (projects/be3/guides/apps/runtime.md,
//! "Late answers and idle editors").

use std::cell::Cell;
use std::collections::VecDeque;
use std::time::Duration;

use be_lib_geometry::{Vec2, vec2};
use be_lib_layers::Layer;
use be_lib_ui_types::LATE_PICTURE;

use crate::changes::changed;

/// How far, in pixels, a picture may differ from the size it was asked for and still be drawn at it.
pub(crate) const SIZE_SLACK: f32 = 1.5;

thread_local! {
    /// When the first of the places shown for their old pictures is let go of.
    static ENDS: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// When a place kept for its old picture is let go of, on the frame clock.
pub(crate) fn next() -> Option<Duration> {
    ENDS.get()
}

/// Marks that something changed once the frame clock's `now` passes that.
pub(crate) fn due(now: Duration) {
    if ENDS.get().is_some_and(|ends| ends <= now) {
        ENDS.set(None);
        changed();
    }
}

/// Whether a picture `drawn` at one size, `pixels` a point, is one of the size `asked`.
fn fits(drawn: Vec2, asked: Vec2, pixels: f32) -> bool {
    let off = (drawn - asked) * pixels;
    off.x.abs() <= SIZE_SLACK && off.y.abs() <= SIZE_SLACK
}

/// The latest place of something an app draws, and those before it that its picture may still be of.
#[derive(Debug, PartialEq)]
pub(crate) struct Places<P> {
    /// Each with the size it asks of the picture, in the picture's points, and since when.
    asked: VecDeque<(P, Vec2, Duration)>,
}

impl<P> Default for Places<P> {
    fn default() -> Self {
        Self {
            asked: VecDeque::new(),
        }
    }
}

impl<P> Places<P> {
    /// It is placed at `place` now, which asks a picture `size` big: one of the size it had is only
    /// moved, its picture with it.
    pub(crate) fn place(&mut self, place: P, size: Vec2, now: Duration) {
        match self.asked.back_mut() {
            Some((last, asked, _)) if fits(*asked, size, 1.0) => (*last, *asked) = (place, size),
            _ => self.asked.push_back((place, size, now)),
        }
        // Those before one given up on are shown no more.
        while let Some((_, _, since)) = self.asked.get(1)
            && *since + LATE_PICTURE <= now
        {
            self.asked.pop_front();
        }
    }

    /// The latest place.
    pub(crate) fn latest(&self) -> Option<&P> {
        self.asked.back().map(|(place, ..)| place)
    }

    /// The place its picture was drawn for, `drawn` big at `pixels` a point, unless another came
    /// `LATE_PICTURE` ago: else the latest.
    pub(crate) fn shown(&self, drawn: Vec2, pixels: f32, now: Duration) -> Option<&P> {
        let at = self
            .asked
            .iter()
            .rposition(|(_, size, _)| fits(drawn, *size, pixels));
        let held = at.and_then(|at| {
            let (_, _, next) = self.asked.get(at + 1)?;
            let ends = *next + LATE_PICTURE;
            (now < ends).then_some((&self.asked[at].0, ends))
        });
        let Some((place, ends)) = held else {
            return self.latest();
        };
        ENDS.set(Some(ENDS.get().map_or(ends, |other| other.min(ends))));
        Some(place)
    }

    /// Where `picture`, the one its app last drew of it, shows now (`shown`).
    pub(crate) fn shown_as(&self, picture: &Layer) -> Option<&P> {
        let points = picture.transform.across().length();
        let size = vec2(picture.size.0 as f32, picture.size.1 as f32) * points;
        self.shown(size, 1.0 / points.max(f32::EPSILON), crate::now())
    }

    pub(crate) fn clear(&mut self) {
        self.asked.clear();
    }
}

#[cfg(test)]
mod tests;
