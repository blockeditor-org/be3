use super::*;

/// A double click on a document's tab edits its name there, which the files then show; what was done
/// is told with Undo beside it, and the keyboard goes back to the document.
#[test]
fn a_tab_is_named_in_its_place() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.double_click("Tab \"Text\"");
    host.wait("#dock.tab.name");
    host.snapshot("a_tab_is_named_in_its_place");
    host.type_text("Plans");
    host.key("Enter");
    host.gone("#dock.tab.name");
    host.wait("TreeItem \"Plans\"");
    host.wait("Tab \"Plans\" selected");
    host.wait("MultilineTextInput focused");

    // The first of the root's own toasts (be-root's `OWN_TOASTS`), once it has slid in.
    host.wait_still("#toast.9223372036854775808");
    host.snapshot("a_tab_named_in_its_place_is_told_with_undo");
    host.click("#toast.9223372036854775808.action.offer");
    host.wait("Tab \"Text\" selected");
    host.close();
}
