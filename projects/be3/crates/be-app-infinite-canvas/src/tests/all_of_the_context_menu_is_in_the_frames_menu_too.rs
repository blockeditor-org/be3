use super::*;
use be_sdk_beui::beui::{Key, Modifiers, PointerButton};
use be_type_example_counter::CounterContent;

/// A finger opens no context menu, so whatever is there has to be somewhere else as well.
#[test]
fn all_of_the_context_menu_is_in_the_frames_menu_too() {
    let counter = Uuid::from_u128(100);
    let mut block = placed(1, CanvasShape::Block, CanvasPoint::new(0.0, -120.0));
    block.set_size(CanvasPoint::new(240.0, 160.0));
    block.block = Some(counter);
    let shape = slab(2, CanvasPoint::new(0.0, 100.0));
    let info = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    let mut editor =
        open(&vector([block.clone(), shape.clone()]), false, &[info]).with_top_bar(false);
    let canvas = editor.rect_of("infinite-canvas.canvas");
    let on = |id: Uuid| format!("infinite-canvas.entity.{id}");
    let rows = |editor: &BeuiTest<CanvasRoot>| shown_under(editor, "infinite-canvas.menu.");
    let block = editor.rect_of(&on(block.id)).center();
    let shape = editor.rect_of(&on(shape.id)).center();
    let empty = canvas.center() - Vec2::new(200.0, 0.0);
    let mut check = |at: Pos2, expected: &[&str], painting: &str| {
        editor.click_with(at, PointerButton::Secondary);
        editor.settle();
        assert_eq!(rows(&editor), expected, "{painting}");
        editor.snapshot(painting);
        let mut all = rows(&editor);
        if editor.shown("infinite-canvas.menu.canvas.arrange") {
            editor.click("infinite-canvas.menu.canvas.arrange");
            editor.settle();
            all = rows(&editor);
            assert!(all.iter().any(|row| row == "canvas.unlock"));
        }
        let elsewhere = editor.menu_ids();
        for row in all {
            assert!(
                elsewhere.contains(&row),
                "{row} is only in the context menu"
            );
        }
        for _ in 0..2 {
            editor.key(Key::Escape, Modifiers::NONE);
            editor.settle();
        }
        editor.settle();
    };
    let edit = [
        "canvas.cut",
        "canvas.copy",
        "canvas.paste",
        "canvas.duplicate",
        "canvas.delete",
    ];
    let on_shape = [&edit[..], &["canvas.arrange"]].concat();
    let on_block = [&["canvas.open", "canvas.rename"], &on_shape[..]].concat();
    check(block, &on_block, "the_context_menu_of_a_block");
    check(shape, &on_shape, "the_context_menu_of_a_shape");
    check(
        empty,
        &["canvas.paste", "canvas.select-all"],
        "the_context_menu_of_an_empty_canvas",
    );
}
