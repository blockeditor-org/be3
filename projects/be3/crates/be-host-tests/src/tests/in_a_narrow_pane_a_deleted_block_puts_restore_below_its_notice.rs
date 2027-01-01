use super::*;

#[test]
fn in_a_narrow_pane_a_deleted_block_puts_restore_below_its_notice() {
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    let more = row_menu(&mut host, "beui demo");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.wait("#workspace.deleted.restore");
    // The first of the root's own toasts (be-root's `OWN_TOASTS`) lies over the notice.
    host.wait_still("#toast.9223372036854775808");
    host.click("#toast.9223372036854775808.dismiss");
    host.run(&["resize", "360x800"]);
    host.run(&["settle"]);
    // The press in the Files focused them, so the narrow window, which stacks the focused
    // pane, shows them: the deleted block's tab is brought up again from Recently Deleted.
    host.click("#file-tree.deleted.row");
    host.pause(600);
    host.click("TreeItem \"beui demo\"");
    // It comes up on its panel, which says it while its page is not shown.
    host.wait_still("#workspace.deleted.restore");
    let bar = host.place("#workspace.deleted");
    let restore = host.place("#workspace.deleted.restore");
    assert!(
        restore.0 + restore.2 <= bar.0 + bar.2 && restore.1 > bar.1 + restore.3 / 2.0,
        "a notice too narrow for its caption and its action puts the action below the caption, \
         inside the bar: Restore at {restore:?} in {bar:?}"
    );
    host.snapshot("in_a_narrow_pane_a_deleted_block_puts_restore_below_its_notice");
    host.close();
}
