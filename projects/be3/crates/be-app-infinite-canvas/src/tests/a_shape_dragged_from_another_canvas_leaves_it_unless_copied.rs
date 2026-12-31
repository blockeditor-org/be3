use super::*;
use be_sdk_beui::DropAction;
use be_sdk_beui::be_sdk::AccessLevel;
use be_sdk_beui::beui::clipboard::CanvasItems;

/// A shape carried out of its canvas shows at home there while it is away, and lands on another
/// at the pointer: a plain drop takes it out of the first, one with the copy keys, or from a
/// canvas that cannot be changed, leaves it.
#[test]
fn a_shape_dragged_from_another_canvas_leaves_it_unless_copied() {
    let mut shape = card();
    shape.text = "Plan".into();
    let mut source = editor(std::slice::from_ref(&shape));
    source.click("infinite-canvas.dock.tool.Cursor");
    let item = format!("infinite-canvas.entity.{}", shape.id);
    let home = source.rect_of(&item);
    source.down(home.center(), PointerButton::Primary);
    source.hover(home.center() + Vec2::new(40.0, 0.0));
    assert_ne!(
        source.rect_of(&item),
        home,
        "over its canvas it moves there"
    );
    assert!(source.take_drags().is_empty(), "and is no one else's");
    source.hover(be_sdk_beui::beui::pos2(-20.0, home.center().y));
    let drags = source.take_drags();
    let [Some(start)] = &drags[..] else {
        panic!("it left the canvas once: {drags:?}");
    };
    assert_eq!(start.label, "Plan");
    assert_eq!(source.rect_of(&item), home, "away, it shows at home");
    source.drag_own(home.center() + Vec2::new(60.0, 0.0), false);
    source.run();
    assert_eq!(
        source.rect_of(&item).center(),
        home.center() + Vec2::new(60.0, 0.0),
        "back over its canvas it moves there again"
    );
    let items = start.items.clone();
    let from = items
        .iter()
        .find_map(|item| item.decode::<CanvasItems>())
        .unwrap()
        .canvas;

    let drop = |action: DropAction, access: AccessLevel, snapshot: bool| {
        let mut target = editor(&[]);
        hold_canvas(&editor(std::slice::from_ref(&shape)), &mut target, from);
        let mut held = target.store().block(from).unwrap();
        held.access = access;
        target.store().add_block(held);
        target.run();
        let at = target.rect_of("infinite-canvas.canvas").center() + Vec2::new(80.0, 40.0);
        target.drag_items(at, items.clone(), false, action);
        target.run();
        let shown = target.rect_of("infinite-canvas.arriving");
        assert_eq!(shown.center(), at, "it shows where it would land");
        if snapshot {
            target.snapshot("a_shape_dragged_over_from_another_canvas_shows_the_room_it_takes");
        }
        target.drag_items(at, items.clone(), true, action);
        target.run();
        let landed = entities(&target);
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0].text, shape.text);
        let place = target.rect_of(&format!("infinite-canvas.entity.{}", landed[0].id));
        assert_eq!(place.center(), shown.center());
        let left = target.content::<CanvasContent>(Some(from));
        Canvas::entities(&left).len()
    };
    let (owned, read) = (AccessLevel::Manage, AccessLevel::View);
    assert_eq!(drop(DropAction::Move, owned, true), 0, "a move takes it");
    assert_eq!(drop(DropAction::Copy, owned, false), 1, "a copy leaves it");
    assert_eq!(
        drop(DropAction::Move, read, false),
        1,
        "as does a canvas only read"
    );

    source.drag_ended(be_sdk_beui::DragEnd::PutDown);
    source.run();
    assert_eq!(source.rect_of(&item), home, "it goes home when put down");
    assert_eq!(entities(&source), [shape]);
}
