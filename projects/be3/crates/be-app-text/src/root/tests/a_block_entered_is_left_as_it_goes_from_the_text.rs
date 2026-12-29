use be_sdk_beui::ChildMode;

use super::*;

/// The same block shown again in its place is one that nobody has entered.
#[test]
fn a_block_entered_is_left_as_it_goes_from_the_text() {
    let mut editor = showing_a_canvas();
    editor.tap(canvas_in(&editor).rect.center());
    editor.run();
    assert_eq!(canvas_in(&editor).mode, entered(1));

    let shown = text(&editor);
    let link = shown.find("![").expect("the link")..shown.len();
    peer_delete(&mut editor, link.clone());
    editor.run();
    peer_insert(&mut editor, link.start, &shown[link]);
    editor.run();
    assert_eq!(canvas_in(&editor).mode, ChildMode::Passive);
}
