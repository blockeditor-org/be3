use be_lib_layers::{Affine, Area, LayerInput, Surface};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};

use super::*;

/// The glass of a dock's panes lies under what is in them, and that of a window over them lies over
/// it, under what is in the window; the dock's own surface covers all of it. Glass takes no press.
#[test]
fn a_dock_lies_on_its_glass_among_its_bodies() {
    let whole = rect((0.0, 0.0), (800.0, 600.0));
    let layer = |id| Layer {
        id: LayerId(id),
        surface: Surface::Root(1),
        size: (800, 600),
        transform: Affine::IDENTITY,
        clip: whole,
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: LayerInput::default(),
    };
    let slab = |rect| EffectSlab {
        effect: "glass".to_owned(),
        panes: vec![EffectPane {
            rect,
            radii: [9.0; 4],
            fill: [0; 4],
            params: Vec::new(),
        }],
    };
    let window = rect((100.0, 100.0), (300.0, 200.0));
    let mut stack = Stack::new(layer(1), None);
    stack.lie_on(&[(0, slab(whole)), (2, slab(window))]);
    for (at, id) in [(0, 10), (1, 11), (2, 12)] {
        stack.below.push((at, vec![layer(id)]));
    }
    let mut layers = Vec::new();
    stack.finish(&mut layers);

    let slab = |slab| LayerId::effect_of(LayerId(1), slab);
    let order: Vec<LayerId> = layers.iter().map(|layer| layer.id).collect();
    let bodies = [10, 11, 12].map(LayerId);
    assert_eq!(
        order,
        [
            slab(0),
            bodies[0],
            bodies[1],
            slab(1),
            bodies[2],
            LayerId(1)
        ]
    );
    let slabs = [&layers[0], &layers[3]];
    assert!(slabs.iter().all(|slab| slab.input.hit == Area::Nowhere));
    assert_eq!(slabs[1].bounds(), window);
}
