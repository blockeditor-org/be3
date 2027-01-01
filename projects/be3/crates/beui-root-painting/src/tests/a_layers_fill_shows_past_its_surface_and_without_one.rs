use super::*;

use be_lib_geometry::{Pos2, Rect, pos2, vec2};
use be_lib_layers::{Affine, LayerId};

/// A painting of a surface `size` points wide and high holding a square of `color`, inset by 4.
fn surface(size: f32, color: [u8; 4]) -> Painting {
    Painting {
        frame: Frame {
            size: [size as u32, size as u32],
            pixels_per_point: 1.0,
            background: [0; 4],
            primitives: vec![Primitive {
                clip: [0.0, 0.0, size, size],
                fade: Fade::NONE,
                rounds: Vec::new(),
                content: Content::RoundedRect(RoundedRect {
                    rect: [4.0, 4.0, size - 4.0, size - 4.0],
                    corner_radius: 2.0,
                    stroke_width: 0.0,
                    color,
                    turn: Turn::NONE,
                }),
            }],
        },
        textures: BTreeMap::new(),
    }
}

fn layer(id: u64, surface: Surface, size: f32, at: Pos2, clip: Rect, fill: [u8; 4]) -> Layer {
    Layer {
        id: LayerId(id),
        surface,
        size: (size as u32, size as u32),
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), at),
        clip,
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: Some(fill),
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: Default::default(),
    }
}

/// A child's layer fills its clip with its backdrop under its surface: a view that grew past
/// what its app last drew shows the backdrop in the room it grew into, not what lies under it.
/// A child not drawn yet shows its fill alone (`Surface::Fill`). Each over a placer's surface
/// that would otherwise show through.
#[test]
fn a_layers_fill_shows_past_its_surface_and_without_one() {
    let placer = layer(
        1,
        Surface::Root(0),
        96.0,
        Pos2::ZERO,
        Rect::from_min_max(Pos2::ZERO, pos2(96.0, 96.0)),
        [30, 30, 36, 255],
    );
    // Drawn at 24 points, laid out at 40 by 32 since: its clip reaches past its surface.
    let grown = layer(
        2,
        Surface::Screen {
            instance: 1,
            surface: 0,
        },
        24.0,
        pos2(8.0, 8.0),
        Rect::from_min_max(Pos2::ZERO, pos2(40.0, 32.0)),
        [230, 230, 240, 255],
    );
    let waiting = layer(
        3,
        Surface::Fill,
        0.0,
        pos2(8.0, 56.0),
        Rect::from_min_max(Pos2::ZERO, pos2(80.0, 32.0)),
        [80, 140, 200, 255],
    );
    let placer_painting = surface(96.0, [200, 60, 60, 255]);
    let grown_painting = surface(24.0, [40, 120, 60, 255]);
    let painted = [
        (placer, Some(Cow::Borrowed(&placer_painting))),
        (grown, Some(Cow::Borrowed(&grown_painting))),
        (waiting, None),
    ];
    let mut composed = compose(&painted, |_| None);
    composed.frame.size = [96, 96];
    beui_paint_snapshot::assert_painting(
        "a_layers_fill_shows_past_its_surface_and_without_one",
        composed,
    );
}
