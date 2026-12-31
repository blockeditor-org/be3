use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Input, Key, Modifiers, PointerButton};
use be_sdk_beui::clipboard::ClipItem;

/// From the context menu under the pointer, from the frame's in the middle of what shows.
#[test]
fn a_paste_goes_where_its_menu_was_opened() {
    let shape = slab(1, CanvasPoint::default());
    let mut editor = editor(std::slice::from_ref(&shape)).with_top_bar(false);
    let on = editor.rect_of(&format!("infinite-canvas.entity.{}", shape.id));
    editor.click(format!("infinite-canvas.entity.{}", shape.id));
    editor.key(Key::C, Modifiers::CTRL);
    let [items] = &editor.take_copied(formats::CANVAS_ITEMS)[..] else {
        panic!("it is copied once");
    };
    let at = on.center() + Vec2::new(-220.0, 130.0);
    editor.click_with(at, PointerButton::Secondary);
    editor.settle();
    editor.click("infinite-canvas.menu.canvas.paste");
    editor.step(vec![Input::Paste(items.clone())]);
    editor.settle();
    let pasted = |editor: &BeuiTest<CanvasRoot>, known: &[Uuid]| {
        let mut new = entities(editor);
        new.retain(|entity| !known.contains(&entity.id));
        assert_eq!(new.len(), 1);
        (
            new[0].id,
            editor
                .rect_of(&format!("infinite-canvas.entity.{}", new[0].id))
                .center(),
        )
    };
    let (first, place) = pasted(&editor, &[shape.id]);
    assert!((place - at).length() < 1.0, "{place:?} is not at {at:?}");

    editor.click_with(at + Vec2::new(0.0, 100.0), PointerButton::Secondary);
    editor.settle();
    editor.key(Key::Escape, Modifiers::NONE);
    editor.settle();
    editor.hover(editor.rect_of("infinite-canvas.dock.tool.Cursor").center());
    editor.pick_menu("canvas.paste");
    editor.step(vec![Input::Paste(items.clone())]);
    editor.settle();
    let (_, place) = pasted(&editor, &[shape.id, first]);
    let middle = editor.rect_of("infinite-canvas.canvas").center();
    assert!(
        (place - middle).length() < 1.0,
        "{place:?} is not at {middle:?}"
    );

    // One asked for there that brings nothing leaves no place behind for one typed.
    let known = entities(&editor)
        .iter()
        .map(|entity| entity.id)
        .collect::<Vec<_>>();
    editor.click_with(at + Vec2::new(0.0, 100.0), PointerButton::Secondary);
    editor.settle();
    editor.click("infinite-canvas.menu.canvas.paste");
    editor.step(vec![Input::Paste(ClipItem {
        data: Vec::new(),
        ..items.clone()
    })]);
    editor.settle();
    let pointer = middle + Vec2::new(150.0, -120.0);
    editor.hover(pointer);
    editor.key(Key::V, Modifiers::CTRL);
    editor.step(vec![Input::Paste(items.clone())]);
    editor.settle();
    let (_, place) = pasted(&editor, &known);
    assert!(
        (place - pointer).length() < 1.0,
        "{place:?} is not at {pointer:?}"
    );
}
