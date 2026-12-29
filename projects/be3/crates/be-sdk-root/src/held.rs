//! What an app draws and the root places changes its place with its picture: what lies over its
//! placer keeps the place its picture was drawn for until the app drew it at the size its new
//! place asks for, so no frame shows the one with the other (projects/be3/guides/apps/runtime.md,
//! "Late answers and idle editors").

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use be_lib_geometry::{Vec2, vec2};
use be_lib_layers::Layer;
use be_lib_ui_types::LATE_PICTURE;

use crate::changes::changed;
use crate::pixels_over;

/// How far, in pixels, a picture may differ from the size it was asked for and still be drawn at it.
pub(crate) const SIZE_SLACK: f32 = 1.5;

thread_local! {
    /// When each place shown for its old picture is let go of, by its `Places`.
    static ENDS: RefCell<BTreeMap<u64, Duration>> = const { RefCell::new(BTreeMap::new()) };
    static GIVEN: Cell<u64> = const { Cell::new(0) };
}

/// When the next place kept for its old picture is let go of, on the frame clock.
pub(crate) fn next() -> Option<Duration> {
    ENDS.with_borrow(|ends| ends.values().min().copied())
}

/// Marks that something changed once the frame clock's `now` passes that.
pub(crate) fn due(now: Duration) {
    let passed = ENDS.with_borrow_mut(|ends| {
        let held = ends.len();
        ends.retain(|_, ends| *ends > now);
        ends.len() < held
    });
    if passed {
        changed();
    }
}

/// The pixels a picture `size` big is asked for in, at `pixels` a point.
fn covered(size: Vec2, pixels: f32) -> Vec2 {
    vec2(
        pixels_over(size.x, pixels) as f32,
        pixels_over(size.y, pixels) as f32,
    )
}

/// How far, in pixels, a picture `drawn` at one size, `pixels` a point, is from one of the size
/// `asked`: none if it is not of that size.
fn off(drawn: Vec2, asked: Vec2, pixels: f32) -> Option<f32> {
    let off = drawn * pixels - covered(asked, pixels);
    let off = off.x.abs().max(off.y.abs());
    (off <= SIZE_SLACK).then_some(off)
}

/// The latest place of something an app draws, and those before it that its picture may still be of.
pub(crate) struct Places<P> {
    /// Names it in `ENDS`.
    id: u64,
    /// Each with the size it asks of the picture, in the picture's points, and since when.
    asked: VecDeque<(P, Vec2, Duration)>,
    /// How many of those are before the one shown last: none of them is gone back to.
    passed: Cell<usize>,
}

impl<P> Default for Places<P> {
    fn default() -> Self {
        GIVEN.set(GIVEN.get() + 1);
        Self {
            id: GIVEN.get(),
            asked: VecDeque::new(),
            passed: Cell::new(0),
        }
    }
}

impl<P> Drop for Places<P> {
    fn drop(&mut self) {
        // The thread may be ending.
        let _ = ENDS.try_with(|ends| ends.borrow_mut().remove(&self.id));
    }
}

impl<P> Places<P> {
    /// It is placed at `place` now, which asks a picture `size` big at `pixels` a point: one of as
    /// many pixels as before is only moved, its picture with it.
    pub(crate) fn place(&mut self, place: P, size: Vec2, pixels: f32, now: Duration) {
        self.asked.drain(..self.passed.take());
        match self.asked.back_mut() {
            Some((last, asked, _)) if covered(*asked, pixels) == covered(size, pixels) => {
                (*last, *asked) = (place, size);
            }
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

    pub(crate) fn latest_mut(&mut self) -> Option<&mut P> {
        self.asked.back_mut().map(|(place, ..)| place)
    }

    /// The place its picture was drawn for, `drawn` big at `pixels` a point, unless another came
    /// `LATE_PICTURE` ago: else the latest. One before the place it answered last is not gone back
    /// to, though a picture drawn for it comes late.
    pub(crate) fn shown(&self, drawn: Vec2, pixels: f32, now: Duration) -> Option<&P> {
        let asked = self.asked.iter().enumerate().skip(self.passed.get()).rev();
        let fitting = asked.filter_map(|(at, (_, size, _))| Some((at, off(drawn, *size, pixels)?)));
        let held = fitting
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .and_then(|(at, _)| {
                let (_, _, next) = self.asked.get(at + 1)?;
                let ends = *next + LATE_PICTURE;
                (now < ends).then_some((at, ends))
            });
        ENDS.with_borrow_mut(|all| match held {
            Some((_, ends)) => {
                all.insert(self.id, ends);
            }
            None => {
                all.remove(&self.id);
            }
        });
        let latest = self.asked.len().checked_sub(1)?;
        let at = held.map_or(latest, |(at, _)| at);
        self.passed.set(at);
        Some(&self.asked[at].0)
    }

    /// Where `picture`, the one its app last drew of it, shows now (`shown`).
    pub(crate) fn shown_as(&self, picture: &Layer) -> Option<&P> {
        let points = picture.transform.across().length();
        let size = vec2(picture.size.0 as f32, picture.size.1 as f32) * points;
        self.shown(size, 1.0 / points.max(f32::EPSILON), crate::now())
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
