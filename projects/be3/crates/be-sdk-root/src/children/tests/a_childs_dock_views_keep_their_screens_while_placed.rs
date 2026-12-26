use super::*;

#[test]
fn a_childs_dock_views_keep_their_screens_while_placed() {
    let child = up(1, ChildMode::Live);
    let editor = EditorInstanceId(1);
    let tab = |tab| child.editor.tab_screen(editor, tab);
    let first = tab(4);
    let second = tab(6);
    assert_eq!(
        (first, second),
        (screen_of(editor, 3), screen_of(editor, 4))
    );
    // Asked again, each keeps its screen; one no longer asked lets its screen go, and a new
    // one never takes a screen still held.
    assert_eq!(tab(4), first);
    child.editor.tabs.borrow_mut().retain(|tab| tab.tab != 4);
    let third = tab(8);
    assert_eq!(third, screen_of(editor, 5));
    assert_eq!(tab(6), second);
    // Nor the one just let go of, whose last frame would show in its place.
    child.editor.tabs.borrow_mut().retain(|tab| tab.tab != 8);
    assert_eq!(tab(10), screen_of(editor, 6));
    // One placed again takes its own again, with its last frame.
    assert_eq!(tab(8), third);
    // Past its editor's numbers, the one let go of the longest ago is given again.
    for more in 100..100 + DISPLAY_SCREENS - 7 {
        tab(more);
    }
    assert_eq!(tab(9999), first);
    // Each editor's screens are its own, numbered from its instance.
    assert_ne!(child.editor.tab_screen(EditorInstanceId(2), 4), first);
}
