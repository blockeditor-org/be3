//! Glass as a view asks its host for it: the name of the effect and what each pane of it looks like.
//! Whatever carries it from one to the other (a framework, the layer list) sees a name and bytes.
//! be-lib-glass draws it.

use be_wasm_schema::Schema;

/// What a host that draws glass calls it.
pub const NAME: &str = "glass";

/// How much of what it is the edge of shows in from there (`GlassLook::only`), in points.
pub const ONLY: f32 = 2.0;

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

/// What glass hangs over. On other glass it lies right on that, or further up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum GlassHang {
    /// What windows lie over, clear of it.
    #[default]
    Behind,
    /// The page of its own window, its back this many thicknesses over it. Its frost scatters more
    /// for that, or the page's words would show through.
    Page(f32),
}

/// A side of a pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum GlassSide {
    Left,
    Right,
}

/// What tells one pane from another. All else (how thick glass is, how it bends light, how its
/// edges shine) is the same for all glass, and be-lib-glass's.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct GlassLook {
    /// The sRGB colour of the plate on it that content lies on, if it has one, which nothing shows
    /// through: only its edges are glass.
    pub plate: Option<[u8; 3]>,
    pub stain: GlassStain,
    /// Light its face adds, as linear red, green and blue.
    pub glow: [f32; 3],
    /// How far it scatters what is behind it: none for clear glass.
    pub frost: f32,
    /// The colour of what its edges reflect, and how much of it they have.
    pub edge: [f32; 3],
    pub edge_strength: f32,
    /// How much of each colour it takes from light on its way through.
    pub absorption: [f32; 3],
    /// How much of each colour it lets through however thick it is: all of it, unless it is stained
    /// glass.
    pub passes: [f32; 3],
    /// How much of each colour is left at the rim of its bevels, highlights too, and ever more of it along
    /// its sides: all of it, unless its edges could not be told from a bright page.
    pub outline: [f32; 3],
    /// The light round about, as linear red, green and blue, which its edges mirror.
    pub around: [f32; 3],
    pub hang: GlassHang,
    /// Whether it is only where the pane it lies in is cut, and no glass itself.
    pub cut: bool,
    /// The side of it that is all there is to see of it, if it is what its view draws itself, such as a
    /// page sliding over another. Glass over it looks as it does without it.
    pub only: Option<GlassSide>,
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
        edge_strength: 0.87,
        absorption: [0.94, 0.255, 0.047],
        passes: [1.0; 3],
        outline: [1.0; 3],
        around: [0.0; 3],
        hang: GlassHang::Behind,
        cut: false,
        only: None,
        reflects: true,
    };

    /// Itself as the parameters of a pane of the effect `NAME`.
    pub fn params(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a look has nothing that cannot be encoded")
    }

    /// The look `params` came from (`GlassLook::params`), if they are one's.
    pub fn of(params: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(params).ok()
    }
}

#[cfg(test)]
mod tests;
