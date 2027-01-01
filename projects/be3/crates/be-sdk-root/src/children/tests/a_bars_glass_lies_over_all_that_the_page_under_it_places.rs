use be_lib_layers::{Affine, LayerInput, Surface};
use be_lib_ui_types::effect::EffectSlab;

use super::*;

/// What a page places over itself is still under a bar over that page, whose glass shows it.
#[test]
fn a_bars_glass_lies_over_all_that_the_page_under_it_places() {
    let layer = |id| Layer {
        id,
        surface: Surface::Root(1),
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
    let glass = EffectSlab {
        effect: "glass".to_owned(),
        panes: Vec::new(),
    };
    let mut page = placing(Vec::new());
    let (place, mut placement, embedded) = panel(true);
    placement.layer = ChildLayer::Above;
    page.panels.push((place, placement, embedded));
    let [dock, bar] = [1, 2].map(LayerId);
    let bodies = [
        (page, layer(PLACER), Vec::new()),
        (Children::default(), layer(bar), vec![glass]),
    ];

    let mut stack = Stack::new(layer(dock), None);
    for (at, (children, body, slabs)) in bodies.into_iter().enumerate() {
        let mut shown = Vec::new();
        let mut escaping = Escaping::default();
        children.layers(&screen(), (body, slabs), None, &mut shown, &mut escaping);
        stack.below.push((at, shown));
    }
    let mut layers = Vec::new();
    stack.finish(&mut layers);
    let order: Vec<LayerId> = layers.iter().map(|layer| layer.id).collect();
    let embedded = LayerId(300);
    assert_eq!(
        order,
        [PLACER, embedded, LayerId::effect_of(bar, 0), bar, dock]
    );
}
