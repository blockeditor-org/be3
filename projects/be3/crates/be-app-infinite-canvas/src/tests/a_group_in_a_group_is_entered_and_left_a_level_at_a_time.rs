use super::*;
use be_sdk_beui::beui::{Key, Modifiers, Pos2};

/// A double click goes one group further in and Escape one out, whichever holds which.
#[test]
fn a_group_in_a_group_is_entered_and_left_a_level_at_a_time() {
    let [mut outer, mut inner] = [group(), group()];
    outer.id = Uuid::from_u128(8);
    inner.id = Uuid::from_u128(9);
    inner.name_holder(outer.id);
    let mut shapes: Vec<CanvasEntity> = (1..=3)
        .map(|index| {
            let at = CanvasPoint::new(index as f32 * 150.0 - 300.0, 0.0);
            slab(index, at)
        })
        .collect();
    shapes[0].name_holder(inner.id);
    shapes[1].name_holder(inner.id);
    shapes[2].name_holder(outer.id);
    let ids: Vec<Uuid> = shapes.iter().map(|shape| shape.id).collect();
    let mut all = vec![outer, inner];
    all.extend(shapes);
    let mut editor = vector_editor(&all);
    let places: Vec<Pos2> = (ids.iter())
        .map(|id| {
            editor
                .rect_of(&format!("infinite-canvas.entity.{id}"))
                .center()
        })
        .collect();
    let selected = |editor: &BeuiTest<CanvasRoot>| editor.label("infinite-canvas.selection");

    editor.click(places[0]);
    assert_eq!(selected(&editor), "Group · 3 objects");
    editor.advance(std::time::Duration::from_secs(1));
    editor.double_click(places[0]);
    assert_eq!(selected(&editor), "Group · 2 objects");
    editor.advance(std::time::Duration::from_secs(1));
    editor.double_click(places[0]);
    assert_eq!(selected(&editor), "Rectangle selected");
    editor.snapshot("a_group_in_a_group_is_entered_and_left_a_level_at_a_time");

    // What the outer one holds is reached from the inner one without leaving both.
    editor.click(places[2]);
    assert_eq!(selected(&editor), "Rectangle selected");
    editor.click(places[1]);
    assert_eq!(selected(&editor), "Group · 2 objects");

    editor.advance(std::time::Duration::from_secs(1));
    editor.double_click(places[1]);
    editor.key(Key::Escape, Modifiers::NONE);
    assert_eq!(selected(&editor), "Group · 2 objects");
    editor.key(Key::Escape, Modifiers::NONE);
    assert_eq!(selected(&editor), "Group · 3 objects");
}
