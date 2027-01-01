use super::*;

/// A slab's frost is read at once for its panes with the most of it and ray by ray for the others,
/// so which those are changes how each looks, wherever the pane that changed is.
#[test]
fn glass_whose_most_frost_changes_is_redrawn_whole() {
    let slab = |frosts: [f32; 2]| {
        let pane = |(frost, left)| EffectPane {
            rect: Rect::from_min_size(pos2(left, 0.0), vec2(100.0, 100.0)),
            radii: [4.0; 4],
            fill: [9, 9, 9, 255],
            params: GlassLook {
                frost,
                ..GlassLook::CLEAR
            }
            .params(),
        };
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: frosts.into_iter().zip([0.0, 700.0]).map(pane).collect(),
        };
        let layer = Layer::effect(&layer(2, 0.0, 1000.0), 1, slab);
        [(layer, Shown::Glass(Cut::default()))]
    };
    let other = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
    let kept = |was, is| {
        let damage = changed_area(&slab(was), &slab(is), EYE)
            .expect("the same order")
            .shown;
        !other.subtract(damage.rects()).is_empty()
    };
    assert!(!kept([0.1, 0.1], [0.1, 0.2]), "more than the other has");
    assert!(!kept([0.1, 0.2], [0.1, 0.1]), "no more than it any more");
    assert!(kept([0.1, 0.1], [0.1, 0.05]), "less, as the other was");
}
