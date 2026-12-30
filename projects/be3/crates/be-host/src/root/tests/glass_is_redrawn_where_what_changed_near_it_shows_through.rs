use super::*;
use be_lib_glass::REACH;

#[test]
fn glass_is_redrawn_where_what_changed_near_it_shows_through() {
    let pane = |left, right, plate: bool| EffectPane {
        rect: Rect::from_min_max(pos2(left, 0.0), pos2(right, 300.0)),
        radii: [4.0; 4],
        fill: [9, 9, 9, 255],
        params: GlassLook {
            plate: plate.then_some([9; 3]),
            ..GlassLook::CLEAR
        }
        .params(),
    };
    let glass = |pane| {
        let slab = EffectSlab {
            effect: NAME.to_owned(),
            panes: vec![pane],
        };
        Layer::effect(&layer(2, 0.0, 1000.0), 1, slab)
    };
    let changed = |glass: Layer, x| {
        let part = Rect::from_min_max(pos2(x, 140.0), pos2(x + 2.0, 160.0));
        let drawn = [
            (layer(1, 0.0, 1000.0), presented(7, 6, None)),
            (glass.clone(), Shown::Glass(Cut::default())),
        ];
        let shown = [
            (layer(1, 0.0, 1000.0), presented(8, 7, Some(vec![part]))),
            (glass, Shown::Glass(Cut::default())),
        ];
        changed_area(&drawn, &shown, EYE)
            .expect("the same order")
            .shown
            .bounds()
    };
    let near = changed(glass(pane(300.0, 600.0, false)), 280.0);
    assert_eq!(near.min.x, 278.0);
    assert_eq!(
        near.max.x,
        284.0 + REACH,
        "as far into the glass as it reaches"
    );
    let far = changed(glass(pane(300.0, 600.0, false)), 100.0);
    assert_eq!(far.width(), 6.0, "glass further away is left as it is");
    let under = changed(glass(pane(300.0, 600.0, true)), 450.0);
    assert!(
        under.width() == 6.0,
        "nothing shows through the inside of a plate"
    );
}
