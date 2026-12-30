use super::*;

#[test]
fn a_peers_caret_and_selection_are_drawn_in_their_color() {
    let mut editor = editor("hello brave new world\nsecond line");
    editor.presence_visible(true);
    // Purple and green, by their numbers.
    others(&mut editor, &[(6, 6, 11), (3, 29, 29)]);
    editor.run();

    editor.snapshot("a_peers_caret_and_selection_are_drawn_in_their_color");

    others(&mut editor, &[(3, 29, 29)]);
    editor.run();
    editor.snapshot("a_peers_caret_and_selection_are_drawn_in_their_color_after_one_leaves");
}
