use super::*;
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use beui_draw::compose::quad;

#[test]
fn a_clipped_or_turned_layer_is_drawn_where_it_shows() {
    let close = |one: [f32; 4], other: [f32; 4]| {
        one.iter()
            .zip(other)
            .all(|(one, other)| (one - other).abs() < 1e-3)
    };
    // A program window of 100 by 50 pixels drawn at two pixels a point, its right half cut off by
    // its pane, its corners rounded.
    let clipped = Layer {
        id: LayerId(1),
        surface: Surface::Host(1),
        size: (100, 50),
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), pos2(10.0, 20.0)),
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(50.0, 50.0)),
        corner_radii: [4.0; 4],
        opacity: 0.5,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: LayerInput::default(),
    };
    let drawn = quad(&clipped, clipped.size, 2.0, [0.0; 2]);
    assert!(
        close(drawn.rect, [20.0, 40.0, 120.0, 140.0]) && close(drawn.uv, [0.0, 0.0, 0.5, 1.0]),
        "the half its pane lets through is drawn where it shows: {drawn:?}"
    );
    assert_eq!(
        (drawn.corner_radii, drawn.opacity),
        ([8.0, 0.0, 0.0, 8.0], 0.5),
        "rounded where it is not cut off, in pixels"
    );
    let whole = Layer {
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0)),
        ..clipped.clone()
    };
    let drawn = quad(&whole, (128, 64), 2.0, [0.0; 2]);
    assert_eq!(
        (drawn.corner_radii, drawn.uv),
        ([8.0; 4], [0.0, 0.0, 100.0 / 128.0, 50.0 / 64.0]),
        "a texture larger than what its surface painted has the surface's corners rounded"
    );

    // A quarter turn about its middle, which is where the upright window's would be.
    let turned = Layer {
        transform: Affine::from_axes(vec2(0.0, 1.0), vec2(-1.0, 0.0), pos2(85.0, -5.0)),
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0)),
        ..clipped
    };
    let drawn = quad(&turned, turned.size, 2.0, [0.0; 2]);
    assert!(
        close(drawn.rect, [20.0, 40.0, 220.0, 140.0])
            && (drawn.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
        "a turned window is drawn turned about its middle: {drawn:?}"
    );
}
