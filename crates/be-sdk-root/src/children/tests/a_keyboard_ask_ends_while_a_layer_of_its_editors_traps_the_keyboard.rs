use super::*;

#[test]
fn a_keyboard_ask_ends_while_a_layer_of_its_editors_traps_the_keyboard() {
    // The editor's own menu is open in its screen, which asks for the keyboard: the ask ends
    // without moving it, and does not stand once the menu closes.
    let mut children = placing(vec![up(1, ChildMode::Live)]);
    ask(&mut children, 1, 1);
    let traps = |editor: EditorInstanceId| editor == EditorInstanceId(1);
    assert_eq!(children.keyboard(&traps, Some(PLACER), &|_| true), None);
    assert_eq!(keyboard(&mut children, Some(PLACER), &[]), None);

    // Another editor's trap holds no ask of this one's.
    ask(&mut children, 1, 2);
    let elsewhere = |editor: EditorInstanceId| editor == EditorInstanceId(2);
    assert_eq!(
        children.keyboard(&elsewhere, Some(PLACER), &|_| true),
        Some(KeyboardMove::Into(LayerId(201)))
    );
}
