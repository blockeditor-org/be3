//! A context's scale: the platform's pixels per point, the zoom on top of it, and the pixels per
//! point that apply, which a simulated screen's density replaces and `Context::scaled` changes
//! for what it runs. A window on a display of its own scale is laid out and drawn at that one
//! instead (`Context::window_painter`).

use std::cell::Cell;

pub(crate) struct Scale {
    applied: Cell<f32>,
    /// The pixels per point of the window laid out or drawn now, if it has its own.
    window: Cell<Option<f32>>,
    native: Cell<f32>,
    zoom: Cell<f32>,
}

impl Default for Scale {
    fn default() -> Self {
        Self {
            applied: Cell::new(1.0),
            window: Cell::new(None),
            native: Cell::new(1.0),
            zoom: Cell::new(1.0),
        }
    }
}

impl Scale {
    /// The pixels per point that apply now: the window's being laid out or drawn, if it has its
    /// own.
    pub(crate) fn applied(&self) -> f32 {
        self.window().unwrap_or_else(|| self.shared())
    }

    /// The pixels per point of the window being laid out or drawn, if it has its own.
    pub(crate) fn window(&self) -> Option<f32> {
        self.window.get()
    }

    /// The pixels per point of every window without its own.
    pub(crate) fn shared(&self) -> f32 {
        self.applied.get()
    }

    /// Applies a window's own pixels per point, or without them the ones windows share,
    /// answering what this replaced, to put back.
    pub(crate) fn enter_window(&self, own: Option<f32>) -> Option<f32> {
        self.window.replace(own)
    }

    pub(crate) fn native(&self) -> f32 {
        self.native.get()
    }

    pub(crate) fn set_native(&self, pixels_per_point: f32) {
        self.native.set(pixels_per_point);
    }

    pub(crate) fn zoom(&self) -> f32 {
        self.zoom.get()
    }

    /// Sets the zoom, if `zoom` is one and another than it was: whether it changed.
    pub(crate) fn set_zoom(&self, zoom: f32) -> bool {
        let changed = zoom.is_finite() && zoom > 0.0 && zoom != self.zoom.get();
        if changed {
            self.zoom.set(zoom);
        }
        changed
    }

    /// Applies the `simulated` screen's pixels per point, or else the platform's zoomed.
    pub(crate) fn apply(&self, simulated: Option<f32>) {
        self.applied
            .set(simulated.unwrap_or_else(|| self.native() * self.zoom()));
    }

    /// Scales what applies by `scale`, answering what applied before, for `restore`.
    pub(crate) fn scale_by(&self, scale: f32) -> (f32, Option<f32>) {
        let window = self.window.get();
        (
            self.applied.replace(self.applied.get() * scale),
            self.window.replace(window.map(|window| window * scale)),
        )
    }

    pub(crate) fn restore(&self, (applied, window): (f32, Option<f32>)) {
        self.applied.set(applied);
        self.window.set(window);
    }
}
