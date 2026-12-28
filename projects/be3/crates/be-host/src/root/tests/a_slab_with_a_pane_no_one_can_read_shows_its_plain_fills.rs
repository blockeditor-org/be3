use super::*;

/// A view may send any bytes as a pane's parameters.
#[test]
fn a_slab_with_a_pane_no_one_can_read_shows_its_plain_fills() {
    let pane = |params| EffectPane {
        rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 20.0)),
        radii: [4.0; 4],
        fill: [9, 9, 9, 255],
        params,
    };
    let is_glass = |params: [_; 2]| {
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: params.into_iter().map(pane).collect(),
        };
        window::is_glass(&Layer::effect(&layer(2, 0.0, 1000.0), 1, slab))
    };
    let look = || GlassLook::CLEAR.params();
    assert!(is_glass([look(), look()]));
    assert!(!is_glass([look(), vec![1, 2, 3].into()]));
}
