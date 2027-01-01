use super::*;
use be_sdk_beui::DropAction;
use be_sdk_beui::beui::clipboard::CanvasItems;

/// What is locked stays where it is, so it isn't in what goes either: it is in one place.
#[test]
fn a_locked_member_stays_as_its_group_goes_to_another_canvas() {
    let group = group();
    let mut shapes = [1, 2].map(|index| {
        let at = CanvasPoint::new(index as f32 * 160.0 - 240.0, 0.0);
        slab(index, at)
    });
    for shape in &mut shapes {
        shape.name_holder(group.id);
    }
    shapes[1].locked = true;
    let [first, locked] = shapes;
    let all = [group.clone(), first.clone(), locked.clone()];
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
    assert_eq!(landed.iter().filter(|held| !held.is_group()).count(), 1);
    let left = Canvas::entities(&target.content::<CanvasContent>(Some(from)));
    let left: Vec<_> = left.iter().map(|held| held.id).collect();
    assert_eq!(left, [group.id, locked.id]);
}
