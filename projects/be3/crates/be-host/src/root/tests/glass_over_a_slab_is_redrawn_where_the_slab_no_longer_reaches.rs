use super::*;

/// Glass meets the slab under it as one plane as large as all its panes, so a pane that moves far
/// from the others changes what glass over the empty middle shows.
#[test]
fn glass_over_a_slab_is_redrawn_where_the_slab_no_longer_reaches() {
    let glass = |id, panes: &[(f32, f32)]| {
        let pane = |&(left, right): &(f32, f32)| EffectPane {
            rect: Rect::from_min_max(pos2(left, 0.0), pos2(right, 300.0)),
            radii: [4.0; 4],
            fill: [9, 9, 9, 255],
            params: GlassLook::CLEAR.params(),
        };
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: panes.iter().map(pane).collect(),
        };
        let layer = Layer::effect(&layer(id, 0.0, 1000.0), 1, slab);
        (layer, Shown::Glass(Cut::default()))
    };
    let over = glass(3, &[(400.0, 500.0)]);
    let far = [glass(2, &[(0.0, 100.0), (800.0, 900.0)]), over.clone()];
    let near = [glass(2, &[(0.0, 100.0), (150.0, 250.0)]), over];
    for (was, is) in [(&far, &near), (&near, &far)] {
        let damage = changed_area(was, is, EYE).expect("the same order").shown;
        let middle = Rect::from_min_max(pos2(400.0, 0.0), pos2(500.0, 300.0));
        assert!(
            middle.subtract(damage.rects()).is_empty(),
            "{:?} leaves some of {middle:?}",
            damage.rects()
        );
    }
}
