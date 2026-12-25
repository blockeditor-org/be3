//! Glass panes a view reports and its host draws under it: what each looks like, as values any
//! framework can fill. be-lib-glass draws them.

use be_lib_geometry::{Rect, pos2};
use be_wasm_schema::Schema;

/// How bright what is behind a pane may show through it, as linear light, so that what is
/// written on it can be read. Its hue is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum GlassStain {
    #[default]
    None,
    AtMost(f32),
    AtLeast(f32),
}

/// What tells one pane from another. All else (how thick glass is, how it bends light, how its
/// edges shine) is the same for all glass, and be-lib-glass's.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct GlassLook {
    /// The colour of a pane content lies on, which nothing shows through: only its edges are
    /// glass. As sRGB red, green and blue.
    pub plate: Option<[u8; 3]>,
    pub stain: GlassStain,
    /// Light its face adds, as linear red, green and blue.
    pub glow: [f32; 3],
    /// How far it scatters what is behind it: none for clear glass.
    pub frost: f32,
    /// The colour of what its edges reflect.
    pub edge: [f32; 3],
    /// How much of each colour it takes from light on its way through.
    pub absorption: [f32; 3],
    /// Whether its flat face reflects, and has the cool cast of glass. Without, black behind it
    /// stays black.
    pub reflects: bool,
}

impl GlassLook {
    pub const CLEAR: Self = Self {
        plate: None,
        stain: GlassStain::None,
        glow: [0.0; 3],
        frost: 0.0,
        edge: [0.15, 0.57, 1.0],
        absorption: [0.94, 0.255, 0.047],
        reflects: true,
    };
}

/// One piece of a slab of glass.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct GlassPane {
    pub rect: Rect,
    /// The rounding of its corners, from its top left clockwise.
    pub radii: [f32; 4],
    pub look: GlassLook,
}

impl GlassPane {
    /// Where what is behind it shows through it: all of glass, and of a plate the `edge` around it.
    pub fn sees(&self, edge: f32) -> Vec<Rect> {
        let whole = self.rect;
        if self.look.plate.is_none() {
            return vec![whole];
        }
        let inside = whole.shrink(edge);
        if !inside.is_positive() {
            return vec![whole];
        }
        let (min, max) = (whole.min, whole.max);
        vec![
            Rect::from_min_max(min, pos2(max.x, inside.min.y)),
            Rect::from_min_max(pos2(min.x, inside.max.y), max),
            Rect::from_min_max(pos2(min.x, inside.min.y), pos2(inside.min.x, inside.max.y)),
            Rect::from_min_max(pos2(inside.max.x, inside.min.y), pos2(max.x, inside.max.y)),
        ]
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            rect: self.rect.scaled(scale),
            radii: self.radii.map(|radius| radius * scale),
            ..self
        }
    }
}
