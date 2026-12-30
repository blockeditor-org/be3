use be_lib_ui_types::effect::EffectPane;

use super::*;

#[test]
fn a_pane_of_glass_in_a_round_corner_is_rounded_with_it() {
    let foot = Layer {
        corner_radii: [0.0, 0.0, 8.0, 8.0],
        ..layer(1, Pos2::ZERO, (200, 100))
    };
    let pane = |rect: Rect, radius: f32| EffectPane {
        rect,
        radii: [radius; 4],
        fill: [0; 4],
        params: Vec::new(),
    };
    let slab = EffectSlab {
        effect: "glass".to_owned(),
        panes: vec![
            pane(rect(0.0, 60.0, 200.0, 40.0), 0.0),
            pane(rect(20.0, 20.0, 100.0, 60.0), 3.0),
        ],
    };
    let shown = Layer::effect(&foot, 0, slab);
    let radii: Vec<_> = shown.panes("glass").map(|pane| pane.radii).collect();
    // In points, two of its pixels each.
    assert_eq!(radii, [[0.0, 0.0, 8.0, 8.0], [1.5; 4]]);
}
