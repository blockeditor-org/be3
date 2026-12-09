use be_sdk_api::{Input, ScreenPlacement, ViewportMetrics};
use beui::{Pos2, Rect, Replay, Vec2};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockDrag {
    pub block_id: Uuid,
    pub block_type: Uuid,
}

pub(super) struct InputForwarder {
    replay: Replay,
}

impl InputForwarder {
    /// `heard` is what modifiers the app last heard, which every view of the app shares: the app
    /// keeps one set of modifiers for all its views. `focused` is whether the view starts out
    /// counted as having the keyboard, which the host tells the app when it announces the view.
    pub(super) fn new(heard: beui::Heard, focused: bool) -> Self {
        Self {
            replay: Replay::hearing(heard, focused),
        }
    }

    pub(super) fn focused(&self) -> bool {
        self.replay.focused()
    }

    /// The input that tells the view the modifiers held now, if the app does not know them.
    pub(super) fn modifiers_now(&mut self) -> Option<Input> {
        self.replay.modifiers_now()
    }

    /// Counts no pointer button as held, as for an app that has heard none go down.
    pub(super) fn forget_presses(&mut self) {
        self.replay.forget_presses();
    }

}

pub(super) fn finer(placement: &ScreenPlacement) -> f32 {
    placement.raster() / placement.scale_factor()
}

pub(super) fn requested_at(metrics: &ViewportMetrics, finer: f32) -> (u32, u32) {
    let scale = finer * metrics.scale_factor / metrics.raster;
    match scale.is_finite() && (scale - 1.0).abs() > 1e-3 {
        true => (
            (metrics.pixel_width as f32 * scale).round() as u32,
            (metrics.pixel_height as f32 * scale).round() as u32,
        ),
        false => (metrics.pixel_width, metrics.pixel_height),
    }
}

pub(super) fn viewport_metrics(
    size: Vec2,
    visible: Rect,
    scale_factor: f32,
    raster: f32,
) -> ViewportMetrics {
    let logical = Vec2 {
        x: size.x.max(0.0),
        y: size.y.max(0.0),
    };
    let visible = visible.intersect(Rect::from_min_size(Pos2::ZERO, size));
    ViewportMetrics {
        logical,
        visible: Pos2::new(visible.min.x.max(0.0), visible.min.y.max(0.0)),
        pixel_width: (visible.width().max(0.0) * raster).round() as u32,
        pixel_height: (visible.height().max(0.0) * raster).round() as u32,
        scale_factor,
        raster,
    }
}
