use be_sdk_beui::ChildMode;

use super::*;

#[test]
fn a_tap_in_a_block_that_has_yet_to_say_how_it_takes_input_goes_into_it() {
    let mut editor = showing_a_canvas();
    let shown = canvas_in(&editor);
    assert_eq!(shown.mode, ChildMode::Passive);
    editor.tap(shown.rect.center());
    editor.run();
    assert_eq!(canvas_in(&editor).mode, entered(1));
}
