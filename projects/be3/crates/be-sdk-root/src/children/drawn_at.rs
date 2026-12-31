//! The size a preview is drawn at: its place's, once a zoom of its placer rests.
//!
//! A preview is a picture, so while its place grows or shrinks in the same shape, as a zoom does to
//! it, its placer stretches the last one, and it is drawn anew once the size has stood for `RESTS`.
//! One first placed, or placed in another shape, whose picture would show it out of shape, is
//! drawn for its place at once.

use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::Duration,
};

use be_lib_geometry::Vec2;

use super::{Child, Editor, changed};

/// How long the size of a preview's place stands before it is drawn anew for it.
pub(super) const RESTS: Duration = Duration::from_millis(150);

/// How far apart two shapes may be, as a part of either, and be the same: a zoom's rounding.
const SAME_SHAPE: f32 = 0.02;

/// The size of a place, in its placer's points, and the pixels a point of it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub(super) points: Vec2,
    pub(super) raster: f32,
}

impl Size {
    pub(super) fn pixels(self) -> Vec2 {
        self.points * self.raster
    }

    /// Whether `other` is this size but for rounding.
    fn is(self, other: Self) -> bool {
        let (one, other) = (self.pixels(), other.pixels());
        (one.x - other.x).abs() < 0.5 && (one.y - other.y).abs() < 0.5
    }
}

/// Whether a place `one` big and one `other` big are the same shape, `within` a part of it.
pub(super) fn same_shape(one: Vec2, other: Vec2, within: f32) -> bool {
    if one == other {
        return true;
    }
    if one.x < 1.0 || one.y < 1.0 || other.x < 1.0 || other.y < 1.0 {
        return false;
    }
    let shape = (one.x / one.y) / (other.x / other.y);
    (1.0 - within..=1.0 + within).contains(&shape)
}

/// The size a preview is drawn at.
#[derive(Default)]
pub(super) struct DrawnAt {
    /// None while it is placed as no preview.
    size: Option<Size>,
    /// The size its place has now, another, and since when on the frame clock.
    next: Option<(Size, Duration)>,
    /// Whether it is among those `WAITING`.
    waiting: bool,
}

impl DrawnAt {
    /// Takes in that its place is `place` big at the frame clock's `now`.
    pub(super) fn placed(&mut self, place: Size, now: Duration) {
        let stands = match (self.size, self.next) {
            (None, _) => true,
            (Some(size), _) if size.is(place) => {
                self.next = None;
                return;
            }
            (_, Some((next, since))) if next.is(place) => {
                if now < since + RESTS {
                    return;
                }
                true
            }
            (Some(size), _) => !same_shape(size.pixels(), place.pixels(), SAME_SHAPE),
        };
        match stands {
            true => (self.size, self.next) = (Some(place), None),
            false => self.next = Some((place, now)),
        }
    }

    pub(super) fn size(&self) -> Option<Size> {
        self.size
    }

    fn rests(&self) -> Option<Duration> {
        self.next.map(|(_, since)| since + RESTS)
    }
}

thread_local! {
    /// The previews whose places' sizes have yet to stand.
    static WAITING: RefCell<Vec<Weak<Editor>>> = const { RefCell::new(Vec::new()) };
}

/// Takes in the size of `child`'s place at the frame clock's `now`, while it is placed as a preview.
pub(super) fn settled(child: &Child, now: Duration) {
    let mut drawn_at = child.editor.drawn_at.borrow_mut();
    if !child.placed || !child.previewed() {
        (drawn_at.size, drawn_at.next) = (None, None);
        return;
    }
    let place = Size {
        points: child.placement.rect.size(),
        raster: child.raster,
    };
    drawn_at.placed(place, now);
    if drawn_at.next.is_some() && !drawn_at.waiting {
        drawn_at.waiting = true;
        WAITING.with_borrow_mut(|waiting| waiting.push(Rc::downgrade(&child.editor)));
    }
}

/// When the next of those waiting is drawn anew, on the frame clock.
pub(super) fn next() -> Option<Duration> {
    WAITING.with_borrow(|waiting| {
        waiting
            .iter()
            .filter_map(|editor| editor.upgrade()?.drawn_at.borrow().rests())
            .min()
    })
}

/// Marks that something changed once the frame clock's `now` passes that, for the settle that
/// follows to have it drawn.
pub(super) fn due(now: Duration) {
    let stood = WAITING.with_borrow_mut(|waiting| {
        let mut stood = false;
        waiting.retain(|editor| {
            let Some(editor) = editor.upgrade() else {
                return false;
            };
            let mut drawn_at = editor.drawn_at.borrow_mut();
            let rests = drawn_at.rests();
            stood |= rests.is_some_and(|rests| rests <= now);
            drawn_at.waiting = rests.is_some_and(|rests| rests > now);
            drawn_at.waiting
        });
        stood
    });
    if stood {
        changed();
    }
}
