//! How a camera's zoom moves (projects/be3/guides/pan_and_zoom.md, Gestures): two fingers hold
//! the zoom they began at until they mean another (`PinchHold`), and a view a command asks for
//! is glided to (`Glide`). Both are stepped by the frames that pass, and know no clock.

#[cfg(test)]
mod tests;

use std::time::Duration;

use be_lib_geometry::{CanvasView, Pos2, Vec2};

/// How far apart two fingers go, or how close, before they zoom: by this much of how far apart
/// they began.
const HOLD: f32 = 0.15;
/// How long the zoom takes to catch up with the fingers as they leave the hold, and to come
/// back to it.
const CATCH: Duration = Duration::from_millis(120);
/// How long a glide to a view takes.
const GLIDE: Duration = Duration::from_millis(200);

/// How far a motion of `length` is after `elapsed` of it, of 1: fast at first, landing slowly.
fn eased(elapsed: Duration, length: Duration) -> f32 {
    let left = 1.0 - (elapsed.as_secs_f32() / length.as_secs_f32()).min(1.0);
    1.0 - left.powi(3)
}

/// Two fingers over a camera, which hold the zoom they began at. Spread or closed past `HOLD`
/// they zoom to what they show, and come back to the zoom they began at within half of it: half,
/// so fingers resting at the edge do not go to and fro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinchHold {
    /// How far apart the fingers began.
    began: f32,
    /// The least and the most it may multiply the zoom by, as logarithms.
    room: (f32, f32),
    /// How far apart they are against that, as a logarithm, and whether that zooms.
    spread: f32,
    zooms: bool,
    /// How far the zoom was from where the fingers have it when they last left the hold or came
    /// back to it, and how long ago that was.
    behind: f32,
    since: Duration,
    /// The zoom, as a logarithm, against the one they began at.
    zoomed: f32,
}

impl PinchHold {
    /// Two fingers that begin `apart`, over a camera whose zoom may be multiplied by no less and no
    /// more than `room`: past it the zoom waits for them to come back.
    pub fn new(apart: f32, room: (f32, f32)) -> Self {
        Self {
            began: apart.max(f32::EPSILON),
            room: (room.0.min(1.0).ln(), room.1.max(1.0).ln()),
            spread: 0.0,
            zooms: false,
            behind: 0.0,
            since: CATCH,
            zoomed: 0.0,
        }
    }

    /// The fingers are `apart` now: what that multiplies the zoom by.
    pub fn moved(&mut self, apart: f32) -> f32 {
        self.spread = (apart.max(f32::EPSILON) / self.began).ln();
        let hold = HOLD.ln_1p();
        let zooms = self.spread.abs() > if self.zooms { hold * 0.5 } else { hold };
        if zooms != self.zooms {
            self.zooms = zooms;
            self.behind = self.zoomed - self.wanted();
            self.since = Duration::ZERO;
        }
        self.take()
    }

    /// `passed` since the last step: what the zoom catching up with the fingers multiplies it by.
    pub fn step(&mut self, passed: Duration) -> f32 {
        self.since = self.since.saturating_add(passed).min(CATCH);
        self.take()
    }

    /// Whether the zoom is still catching up, so another step moves it.
    pub fn moving(&self) -> bool {
        self.since < CATCH
    }

    /// Catches up at once.
    pub fn finish(&mut self) -> f32 {
        self.step(CATCH)
    }

    /// Where the fingers have the zoom.
    fn wanted(&self) -> f32 {
        match self.zooms {
            true => self.spread.clamp(self.room.0, self.room.1),
            false => 0.0,
        }
    }

    fn take(&mut self) -> f32 {
        let zoomed = self.wanted() + self.behind * (1.0 - eased(self.since, CATCH));
        (zoomed - std::mem::replace(&mut self.zoomed, zoomed)).exp()
    }
}

/// A camera on its way from a view to another, which its owner holds and may move meanwhile. The
/// zoom changes by the same share each moment, about the point that shows at the same place in
/// both views, if one does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: CanvasView,
    since: Duration,
}

impl Glide {
    pub fn new(from: CanvasView) -> Self {
        Self {
            from,
            since: Duration::ZERO,
        }
    }

    /// `passed` since the last step: whether it is still on its way.
    pub fn step(&mut self, passed: Duration) -> bool {
        self.since = self.since.saturating_add(passed);
        self.since < GLIDE
    }

    /// The view on its way `to`.
    pub fn at(&self, to: CanvasView) -> CanvasView {
        let from = self.from;
        let gone = eased(self.since, GLIDE);
        let scale = from.scale * (to.scale / from.scale).powf(gone);
        let zooms = to.scale - from.scale;
        let share = match zooms.abs() > from.scale * 1e-3 {
            true => (scale - from.scale) / zooms,
            false => gone,
        };
        CanvasView::new(from.origin + (to.origin - from.origin) * share, scale)
    }

    /// Pans it, as its owner pans where it goes: a pan under way goes on under the pointer.
    pub fn pan(&mut self, by: Vec2) {
        self.from.origin += by;
    }
}

/// `view` zoomed by `factor` within `limits`, `about` staying where it shows.
pub fn zoomed(view: CanvasView, factor: f32, about: Pos2, limits: (f32, f32)) -> CanvasView {
    let (min, max) = limits;
    let scale = (view.scale * factor).clamp(min.min(max), max.max(min));
    CanvasView::new(about + (view.origin - about) * (scale / view.scale), scale)
}
