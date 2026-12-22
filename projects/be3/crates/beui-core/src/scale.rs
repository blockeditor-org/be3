//! A context's scale: the platform's pixels per point, and the pixels per point that apply, which a simulated screen's density replaces and `Context::scaled` changes
//! for what it runs.

use std::cell::Cell;

pub(crate) struct Scale {
    applied: Cell<f32>,
    native: Cell<f32>,
}

impl Default for Scale {
    fn default() -> Self {
        Self {
            applied: Cell::new(1.0),
            native: Cell::new(1.0),
        }
    }
}

impl Scale {
    /// The pixels per point that apply now.
    pub(crate) fn applied(&self) -> f32 {
        self.applied.get()
    }

    pub(crate) fn native(&self) -> f32 {
        self.native.get()
    }

    pub(crate) fn set_native(&self, pixels_per_point: f32) {
        self.native.set(pixels_per_point);
    }

    /// Applies the `simulated` screen's pixels per point, or else the platform's.
    pub(crate) fn apply(&self, simulated: Option<f32>) {
        self.applied.set(simulated.unwrap_or_else(|| self.native()));
    }

    /// Scales what applies by `scale`, answering what applied before, for `restore`.
    pub(crate) fn scale_by(&self, scale: f32) -> f32 {
        self.applied.replace(self.applied.get() * scale)
    }

    pub(crate) fn restore(&self, applied: f32) {
        self.applied.set(applied);
    }
}
