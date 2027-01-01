use super::*;
use be_sdk_beui::DropAction;
use be_sdk_beui::beui::clipboard::CanvasItems;

/// A group carried to another canvas brings all it holds, held as it was, and leaves nothing.
#[test]
fn a_group_dragged_to_another_canvas_is_a_group_there_and_gone_here() {
    let group = group();
    let mut shapes = [1, 2].map(|index| {
        let at = CanvasPoint::new(index as f32 * 160.0 - 240.0, 0.0);
        slab(index, at)
    });
    for shape in &mut shapes {
        shape.name_holder(group.id);
    }
    let [first, second] = shapes;
    let all = [group, first.clone(), second];
    let mut source = editor(&all);
    source.click("infinite-canvas.dock.tool.Cursor");
    let home = source.rect_of(&format!("infinite-canvas.entity.{}", first.id));
    source.down(home.center(), PointerButton::Primary);
    source.hover(home.center() + Vec2::new(40.0, 0.0));
    source.hover(be_sdk_beui::beui::pos2(-20.0, home.center().y));
    let drags = source.take_drags();
    let [Some(start)] = &drags[..] else {
        panic!("it left the canvas once: {drags:?}");
    };
    assert_eq!(start.label, "Group");
    let items = start.items.clone();
    let decoded = items.iter().find_map(|item| item.decode::<CanvasItems>());
    let from = decoded.unwrap().canvas;

    let mut target = editor(&[]);
    hold_canvas(&editor(&all), &mut target, from);
    target.run();
    let at = target.rect_of("infinite-canvas.canvas").center();
    target.drag_items(at, items, true, DropAction::Move);
    target.run();

    let landed = entities(&target);
    let [group, held @ ..] = &landed[..] else {
        panic!("nothing landed");
    };
    assert!(group.is_group() && held.len() == 2);
    assert!(held.iter().all(|held| held.holder() == Some(group.id)));
    let left = target.content::<CanvasContent>(Some(from));
    assert_eq!(Canvas::entities(&left), []);
}
