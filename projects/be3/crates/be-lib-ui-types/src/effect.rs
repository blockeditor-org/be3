//! Effects a view has its host draw under it, such as glass: where, and by a name and parameters
//! only the view and the host's renderer of that effect understand. All between them only carry
//! them, so an effect is added without changing any of it.

use be_lib_geometry::{Rect, Vec2};
use be_wasm_schema::Schema;

/// Whether a host draws effects under its windows. One it has none of by name shows what fills its
/// panes instead.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum HostEffects {
    #[default]
    None,
    /// The processor draws them, which costs more than they are worth unasked.
    Slow,
    Drawn,
}

/// One pane of an effect.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct EffectPane {
    pub rect: Rect,
    /// The rounding of its corners, from its top left clockwise.
    pub radii: [f32; 4],
    /// What would fill it if nothing drew the effect, as sRGB red, green, blue and alpha, not
    /// premultiplied.
    pub fill: [u8; 4],
    /// The effect's own parameters.
    pub params: Vec<u8>,
}

impl EffectPane {
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            rect: self.rect.scaled(scale),
            radii: self.radii.map(|radius| radius * scale),
            ..self
        }
    }

    pub fn is_finite(&self) -> bool {
        let Rect { min, max } = self.rect;
        let mut lengths = [min.x, min.y, max.x, max.y].into_iter().chain(self.radii);
        lengths.all(f32::is_finite)
    }
}

/// Panes of one effect that lie at one height, bottom first.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct EffectSlab {
    /// The effect's name, as its host offers it.
    pub effect: String,
    pub panes: Vec<EffectPane>,
}

impl EffectSlab {
    pub fn scaled(self, scale: f32) -> Self {
        let panes = self.panes.into_iter();
        Self {
            panes: panes.map(|pane| pane.scaled(scale)).collect(),
            ..self
        }
    }

    pub fn translated(self, by: Vec2) -> Self {
        let panes = self.panes.into_iter();
        let moved = panes.map(|pane| EffectPane {
            rect: pane.rect.translate(by),
            ..pane
        });
        Self {
            panes: moved.collect(),
            ..self
        }
    }
}
