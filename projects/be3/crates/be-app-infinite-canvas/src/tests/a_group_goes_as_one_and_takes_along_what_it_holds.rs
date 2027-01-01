use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

/// A group dragged, copied, hidden, locked, taken apart or deleted is one thing with what it
/// holds, and each of those is one undo step.
#[test]
fn a_group_goes_as_one_and_takes_along_what_it_holds() {
    let mut group = group();
    group.id = Uuid::from_u128(9);
    let [mut left, mut right] = [1, 2].map(|index| {
        let at = CanvasPoint::new(index as f32 * 160.0 - 240.0, 0.0);
        slab(index, at)
    });
    left.name_holder(group.id);
    right.name_holder(group.id);
    let outside = slab(3, CanvasPoint::new(0.0, 160.0));
    let start = [group.clone(), left.clone(), right.clone(), outside.clone()];
    let mut editor = vector_editor(&start);
    let before = entities(&editor);
    let ids = |editor: &BeuiTest<CanvasRoot>| {
        let ids = entities(editor).into_iter().map(|entity| entity.id);
        ids.collect::<Vec<_>>()
    };
    let shown = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        editor.rect_of(&format!("infinite-canvas.entity.{id}"))
    };
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };

    let from = shown(&editor, left.id).center();
    let (was, stays) = (shown(&editor, right.id), shown(&editor, outside.id));
    editor.drag(from, from + Vec2::new(0.0, -50.0));
    assert_eq!(
        shown(&editor, right.id),
        was.translate(Vec2::new(0.0, -50.0))
    );
    assert_eq!(shown(&editor, outside.id), stays);
    let moved = entities(&editor);
    undo(&mut editor);
    assert_eq!(entities(&editor), before, "a drag is one step");
    assert_ne!(moved, before);

    editor.key(Key::D, ctrl);
    let copied = entities(&editor);
    let [.., copy, first, second] = &copied[..] else {
        panic!("a copy of the group and of both it holds");
    };
    assert_eq!(copied.len(), 7);
    assert!(copy.is_group() && copy.id != group.id);
    assert_eq!([first.holder(), second.holder()], [Some(copy.id); 2]);
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "Group · 2 objects"
    );
    undo(&mut editor);
    assert_eq!(entities(&editor), before, "a copy is one step");

    editor.click(shown(&editor, left.id).center());
    editor.click("infinite-canvas.arrange.canvas.lock");
    let from = shown(&editor, left.id).center();
    editor.advance(std::time::Duration::from_secs(1));
    editor.drag(from, from + Vec2::new(0.0, -50.0));
    assert_eq!(
        shown(&editor, left.id).center(),
        from,
        "it is locked with its group"
    );
    editor.click("infinite-canvas.arrange.canvas.unlock");

    editor.click(format!("infinite-canvas.layer.{}.visibility", group.id));
    editor.snapshot("a_group_goes_as_one_and_takes_along_what_it_holds");
    editor.click(shown(&editor, outside.id).center());
    editor.click(from);
    assert_eq!(editor.label("infinite-canvas.selection"), "Canvas");
    editor.click(format!("infinite-canvas.layer.{}.visibility", group.id));
    editor.click(from);
    editor.click("infinite-canvas.arrange.canvas.ungroup");
    assert_eq!(ids(&editor), [left.id, right.id, outside.id]);
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "2 objects selected"
    );
    undo(&mut editor);
    assert_eq!(entities(&editor), before);

    editor.click(shown(&editor, left.id).center());
    editor.click("infinite-canvas.selection-bar.delete");
    assert_eq!(ids(&editor), [outside.id]);
    undo(&mut editor);
    assert_eq!(entities(&editor), before);
}
