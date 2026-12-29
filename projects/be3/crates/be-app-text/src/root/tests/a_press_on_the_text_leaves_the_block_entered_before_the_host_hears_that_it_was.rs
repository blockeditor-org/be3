use be_sdk_beui::ChildMode;

use super::*;

/// The host takes a block back as someone presses elsewhere, but only one it heard was entered.
#[test]
fn a_press_on_the_text_leaves_the_block_entered_before_the_host_hears_that_it_was() {
    let mut editor = showing_a_canvas();
    let above = editor.rect_of("text.surface").min + Vec2::new(40.0, 20.0);
    let block = canvas_in(&editor).rect.center();
    editor.tap(block);
    editor.tap(above);
    editor.run();
    assert_eq!(canvas_in(&editor).mode, ChildMode::Passive);

    editor.tap(block);
    editor.run();
    assert_eq!(canvas_in(&editor).mode, entered(2));
}
