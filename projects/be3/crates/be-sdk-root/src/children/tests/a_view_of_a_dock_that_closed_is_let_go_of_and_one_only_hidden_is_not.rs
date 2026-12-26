use super::*;

/// Every tab's page on a phone is a view of the workspace's one editor, which never goes: what is
/// kept of a page goes with its tab.
#[test]
fn a_view_of_a_dock_that_closed_is_let_go_of_and_one_only_hidden_is_not() {
    let editor = EditorInstanceId(1);
    let (mut tabs, mut given) = (Vec::new(), GivenScreens::new());
    let files = tab_screen_of(&mut tabs, &mut given, editor, 4);
    let text = tab_screen_of(&mut tabs, &mut given, editor, 6);
    let closed = |screen, tabs: &[TabScreen], declared: &[u64]| {
        closed(screen, tabs, &given, editor, |view| {
            declared.contains(&view)
        })
    };
    assert!(!closed(text, &tabs, &[4]), "closed, it still slides away");
    tabs.retain(|tab| tab.tab != 6);
    assert!(!closed(text, &tabs, &[4, 6]), "hidden, it comes back");
    assert!(closed(text, &tabs, &[4]));
    assert!(!closed(files, &tabs, &[4]));
    let main = main_screen(editor);
    assert!(!closed(main, &tabs, &[4]), "no view of the dock");
}
