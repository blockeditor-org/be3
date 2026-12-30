use super::*;
use std::time::Duration;

#[test]
fn a_locked_layer_is_not_carried_in_the_panel_nor_anything_into_one() {
    for locks in ["none", "layer", "group"] {
        let mut group = group();
        group.locked = locks == "group";
        let mut shapes = [1, 2].map(|index| {
            let at = CanvasPoint::new(index as f32 * 160.0 - 320.0, 0.0);
            slab(index, at)
        });
        shapes[0].locked = locks == "layer";
        for held in &mut shapes[1..] {
            held.name_holder(group.id);
        }
        let ids = shapes.clone().map(|shape| shape.id);
        let mut all = shapes.to_vec();
        all.insert(1, group.clone());
        let mut editor = open_sized(&vector(all), false, &[], Some(Vec2::new(900.0, 1400.0)));
        let row = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
            editor.rect_of(&format!("infinite-canvas.layer.{id}.row"))
        };
        let grab = row(&editor, ids[0]).center();
        let past = row(&editor, ids[1]).center() - Vec2::new(0.0, 6.0);
        editor.down(grab, PointerButton::Primary);
        editor.hover(grab - Vec2::new(0.0, 6.0));
        editor.hover(past);
        editor.advance(Duration::from_millis(150));
        editor.run();
        editor.up(past, PointerButton::Primary);
        editor.settle();
        let held = entities(&editor);
        let moved = held.iter().find(|held| held.id == ids[0]).unwrap();
        assert_eq!(moved.holder().is_some(), locks == "none", "locked: {locks}");
    }
}
