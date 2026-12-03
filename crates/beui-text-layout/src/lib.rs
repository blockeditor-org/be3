//! Shaped text and its layout, for any beui core: a `Galley` is a run of text shaped in one font
//! (its glyphs, lines and cursor positions), and `rich::RichLayout` breaks lines over runs of
//! many styles and inline objects. Shaping is the caller's, through `rich::Shaper` (beui-core's
//! fonts natively); this crate knows nothing of documents or painting.

mod galley;
pub mod rich;

pub use galley::{
    Galley, GalleyLine, Glyph, GlyphId, GlyphImage, GlyphRaster, GlyphRasterizer, Wraps,
};
