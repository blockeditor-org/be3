use super::*;
use beui_paint_snapshot::{Glyph, RoundedRect, Turn};

/// A glyph lays its texels through the paint's transform; the faded rect drawn after it
/// ramps in the target's pixels all the same, at its own edges.
#[test]
fn a_fade_after_a_glyph_ramps_where_its_rect_is() {
    let coverage = Texture::encode([2, 1], &[[255; 4], [255; 4]]).unwrap();
    let glyph = Primitive {
        clip: [0.0, 0.0, 16.0, 4.0],
        fade: Fade::NONE,
        rounds: Vec::new(),
        content: Content::Glyph(Glyph {
            rect: [12.0, 3.0, 16.0, 4.0],
            texture: 7,
            color: [255, 0, 0, 255],
            turn: Turn::NONE,
        }),
    };
    let faded = Primitive {
        clip: [0.0, 0.0, 16.0, 2.0],
        fade: Fade {
            rect: [0.0, 0.0, 16.0, 2.0],
            widths: [4.0, 0.0, 4.0, 0.0],
        },
        rounds: Vec::new(),
        content: Content::RoundedRect(RoundedRect {
            rect: [0.0, 0.0, 16.0, 2.0],
            corner_radius: 0.0,
            stroke_width: 0.0,
            color: [255, 255, 255, 255],
            turn: Turn::NONE,
        }),
    };
    let snapshot = Snapshot::of(
        Frame {
            size: [16, 4],
            pixels_per_point: 1.0,
            background: [0, 0, 0, 255],
            primitives: vec![glyph, faded],
        },
        BTreeMap::from([(7, coverage)]),
    );

    let image = crate::render(&snapshot, 0).unwrap();

    let at = |x: u32| image.get_pixel(x, 0).0[0];
    assert!(at(0) < 64, "the left edge fades out: {}", at(0));
    assert_eq!(at(6), 255, "between the ramps the rect shows whole");
    assert_eq!(at(9), 255, "between the ramps the rect shows whole");
    assert!(at(15) < 64, "the right edge fades out: {}", at(15));
}
