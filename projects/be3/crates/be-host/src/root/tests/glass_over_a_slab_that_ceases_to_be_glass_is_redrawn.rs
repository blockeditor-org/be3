use super::*;
use beui::vec2;

/// A slab lies right on the one under it, so it is further away once that is glass no more, turned
/// as the desktop turns or with a pane that can't be read, however far apart the two are.
#[test]
fn glass_over_a_slab_that_ceases_to_be_glass_is_redrawn() {
    let slab = |id, left: f32| {
        let pane = EffectPane {
            rect: Rect::from_min_size(pos2(left, 0.0), vec2(100.0, 100.0)),
            radii: [4.0; 4],
            fill: [9, 9, 9, 255],
            params: GlassLook::CLEAR.params(),
        };
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: vec![pane],
        };
        Layer::effect(&layer(id, 0.0, 1000.0), 1, slab)
    };
    let shown = |under| {
        let over = (slab(3, 700.0), Shown::Glass(Cut::default()));
        [(slab(2, 0.0), under), over]
    };
    let glass = || shown(Shown::Glass(Cut::default()));
    let filled = || shown(Shown::Fill);
    for (was, is) in [(glass(), filled()), (filled(), glass())] {
        let mut is = is;
        // It looks otherwise too.
        is[0].0.opacity = 0.5;
        let damage = changed_area(&was, &is, 1.0).expect("the same order");
        let over = Rect::from_min_size(pos2(700.0, 0.0), vec2(100.0, 100.0));
        assert!(
            over.subtract(damage.rects()).is_empty(),
            "{:?} leaves some of {over:?}",
            damage.rects()
        );
    }
}
