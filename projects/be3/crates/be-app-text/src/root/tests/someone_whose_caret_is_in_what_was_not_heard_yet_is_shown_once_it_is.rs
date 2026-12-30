use super::*;

#[test]
fn someone_whose_caret_is_in_what_was_not_heard_yet_is_shown_once_it_is() {
    let mut editor = editor("hello world");
    editor.presence_visible(true);
    let typed = Position(Pos {
        client: PEER,
        offset: 2,
    });
    editor.set_peers(None, other(3, typed, typed).to_vec());
    editor.run();
    assert_eq!(can_go_to(&editor, 3), Some(false));
    editor.snapshot("a_caret_in_what_was_not_heard_yet_is_not_drawn");

    peer_insert(&mut editor, 5, " brave");
    editor.run();
    assert_eq!(can_go_to(&editor, 3), Some(true));
    editor.snapshot("a_caret_in_what_was_not_heard_yet_is_drawn_once_it_is");
}
