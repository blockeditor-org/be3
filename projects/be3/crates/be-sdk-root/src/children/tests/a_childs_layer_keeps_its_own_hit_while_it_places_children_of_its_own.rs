use be_lib_layers::{Affine, Area, LayerInput, Surface};

use super::*;

/// A child's layer is the placer of its own children (`Children::layers` is handed it), and it
/// keeps the hit its own placement gave it: a passive child above its placer is hit nowhere,
/// and an active one keeps the cut-outs of the occluders over it, though children it places take
/// presses of their own. Those are holes in it, added to what it has.
#[test]
fn a_childs_layer_keeps_its_own_hit_while_it_places_children_of_its_own() {
    let cut = Area::Region(vec![rect((0.0, 0.0), (800.0, 300.0))]);
    for (given, mode) in [
        (Area::Nowhere, ChildMode::Live),
        (cut.clone(), ChildMode::Live),
        (Area::Nowhere, ChildMode::Passive),
    ] {
        let mut children = placing(Vec::new());
        let (place, mut placement, layer) = panel(true);
        placement.mode = mode;
        placement.layer = ChildLayer::Below;
        children.panels.push((place, placement, layer));
        let placer = Layer {
            id: PLACER,
            surface: Surface::Screen {
                instance: 5,
                surface: 0,
            },
            size: (800, 600),
            transform: Affine::scaling(0.5),
            clip: rect((0.0, 0.0), (800.0, 600.0)),
            corner_radii: [0.0; 4],
            opacity: 1.0,
            fill: None,
            effect: None,
            shown: true,
            keeps_finger: false,
            input: LayerInput {
                hit: given.clone(),
                ..LayerInput::default()
            },
        };
        let mut layers = Vec::new();
        children.layers(
            &screen(),
            (placer, Vec::new()),
            None,
            &mut layers,
            &mut Escaping::default(),
        );
        let placer = layers
            .iter()
            .find(|layer| layer.id == PLACER)
            .expect("the placer shows");
        assert_eq!(
            placer.input.hit, given,
            "its own hit stays, whatever it places ({mode:?})"
        );
        let panel = layers
            .iter()
            .find(|layer| layer.id == LayerId(300))
            .expect("the panel shows");
        match mode {
            ChildMode::Passive => {
                assert_eq!(
                    panel.input.hit,
                    Area::Nowhere,
                    "a passive child is hit nowhere"
                );
                assert!(placer.input.holes.is_empty(), "and makes no hole");
            }
            _ => {
                assert_eq!(panel.input.hit, Area::Whole);
                assert_eq!(
                    placer.input.holes.len(),
                    1,
                    "an active child below is a hole in its placer"
                );
            }
        }
    }
}
