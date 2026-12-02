use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use beui::{Rect, pos2};

use crate::root::window::changed_area;

fn layer(id: u64, x: f32, size: f32) -> Layer {
    Layer {
        id: LayerId(id),
        surface: Surface::Root(id as u32),
        size: (size as u32, size as u32),
        transform: Affine {
            x,
            ..Affine::IDENTITY
        },
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size, size)),
        corner_radius: 0.0,
        opacity: 1.0,
        shown: true,
        input: LayerInput::default(),
    }
}

#[test]
fn the_root_window_redraws_only_the_layers_a_frame_changed() {
    let same = |a: &u64, b: &u64| a == b;
    // The window: a large layer below, a small one above it, each with its texture's generation.
    let drawn = vec![(layer(1, 0.0, 1000.0), 7), (layer(2, 100.0, 20.0), 3)];

    let moved = vec![(layer(1, 0.0, 1000.0), 7), (layer(2, 130.0, 20.0), 3)];
    let damage = changed_area(&drawn, &moved, same).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(100.0, 0.0), pos2(150.0, 20.0)),
        "a small layer moving redraws where it was and is, not the large layer under it"
    );

    let redrawn = vec![(layer(1, 0.0, 1000.0), 7), (layer(2, 100.0, 20.0), 4)];
    let damage = changed_area(&drawn, &redrawn, same).expect("the same layers");
    assert_eq!(damage.bounds(), Rect::from_min_max(pos2(100.0, 0.0), pos2(120.0, 20.0)));

    assert!(changed_area(&drawn, &drawn, same).is_some_and(|damage| damage.is_empty()));
    let restacked = vec![(layer(2, 100.0, 20.0), 3), (layer(1, 0.0, 1000.0), 7)];
    assert_eq!(changed_area(&drawn, &restacked, same), None, "a new stack redraws everything");
}
