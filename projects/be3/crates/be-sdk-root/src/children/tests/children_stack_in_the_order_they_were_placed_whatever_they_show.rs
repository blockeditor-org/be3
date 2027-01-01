use be_lib_layers::{Affine, Area, LayerInput, Surface};

use super::*;

/// A host panel and a program window placed in one view: the later covers the earlier, and an
/// occluder placed after both keeps the presses for their placer.
#[test]
fn children_stack_in_the_order_they_were_placed_whatever_they_show() {
    let (first, second) = (0, 1);
    for (panel_at, window_at) in [(first, second), (second, first)] {
        let mut children = placing(Vec::new());
        let (place, placement, layer) = panel(true);
        let mut windowed = placement.clone();
        windowed.child = ChildId(10);
        let window = WindowPlace {
            editor: place.editor,
            view: place.view,
            window: be_sdk_api::HostWindowId(4),
            size: be_lib_geometry::vec2(100.0, 100.0),
        };
        let cover = rect((0.0, 0.0), (100.0, 20.0));
        for (child, at) in [(placement.child, panel_at), (windowed.child, window_at)] {
            let stacked = Stacked {
                at,
                occluders: vec![cover],
                inert: false,
            };
            let key = (place.editor, place.view, child);
            children.stacking.insert(key, stacked);
        }
        children.panels.push((place, placement, layer));
        children.windows.push((window, windowed));
        let placer = Layer {
            id: PLACER,
            surface: Surface::Screen {
                instance: 5,
                surface: 0,
            },
            size: (800, 600),
            transform: Affine::IDENTITY,
            clip: rect((0.0, 0.0), (800.0, 600.0)),
            corner_radii: [0.0; 4],
            opacity: 1.0,
            fill: None,
            effect: None,
            shown: true,
            held: false,
            keeps_finger: false,
            input: LayerInput::default(),
        };
        let mut layers = Vec::new();
        children.layers(
            &screen(),
            (placer, Vec::new()),
            None,
            &mut layers,
            &mut Escaping::default(),
        );
        let order: Vec<_> = layers.iter().map(|layer| layer.id).collect();
        let mut expected = [(panel_at, LayerId(300)), (window_at, window.layer())];
        expected.sort_unstable();
        assert_eq!(order, [expected[0].1, expected[1].1, PLACER]);
        for layer in &layers[..2] {
            assert_eq!(
                layer.input.hit,
                Area::Region(vec![rect((0.0, 20.0), (100.0, 100.0))])
            );
        }
        let holes = &layers[2].input.holes;
        assert!(holes.iter().all(|hole| hole.occluders == [cover]) && holes.len() == 2);
    }
}
