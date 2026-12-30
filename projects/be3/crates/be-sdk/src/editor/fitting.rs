use be_lib_geometry::{Pos2, Rect, Vec2};
use be_sdk_api::{FitArea, FrameChrome, ViewChange};

use super::Editor;
use crate::toolkit::Toolkit;

/// How far off the middle counts as in it, in points.
const CENTRED: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    World,
    Centre,
    Area(Rect),
}

impl Editor {
    /// Shows `world` as large as `room` holds it, in its middle, no larger than `max_scale`:
    /// whether that moves the camera.
    pub fn fit(&self, world: Rect, room: Rect, max_scale: f32) -> bool {
        let Some(view) = self.frame_view() else {
            return false;
        };
        let room = Rect::from_min_size(room.min, room.size().max(Vec2::splat(1.0)));
        let scale = (room.width() / world.width().max(f32::EPSILON))
            .min(room.height() / world.height().max(f32::EPSILON))
            .min(max_scale);
        let off = room.center() - view.to_screen(world.center());
        let moves =
            (scale / view.scale.max(f32::EPSILON) - 1.0).abs() > 1e-4 || off.length() > CENTRED;
        if moves {
            self.show_at(room.center(), world.center(), Some(scale));
        }
        moves
    }
}

impl Toolkit {
    pub fn fit_area(&self, fit: Fit) -> FitArea {
        match fit {
            Fit::World => FitArea::World,
            Fit::Centre => FitArea::Centre,
            Fit::Area(rect) => FitArea::Rect(self.to_host(rect)),
        }
    }

    pub fn fit_now(&self, fit: Option<Fit>) {
        let state = self.0.state();
        let shown = &state.shown;
        if shown.chrome.get() == FrameChrome::Drawn && shown.placed_content.get().is_none() {
            state.host.change_view(ViewChange::Fit);
            return;
        }
        let (Some(fit), Some(world)) = (fit, shown.world.get()) else {
            return;
        };
        let world = match fit {
            Fit::World => Rect::from_min_size(Pos2::ZERO, world),
            Fit::Centre => {
                Rect::from_center_size(Pos2::new(world.x * 0.5, world.y * 0.5), Vec2::ZERO)
            }
            Fit::Area(rect) => rect,
        };
        self.0.fit(world, shown.placed.get(), f32::INFINITY);
    }
}
