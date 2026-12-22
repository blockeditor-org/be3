use super::*;

#[test]
fn be_root_on_a_phone_hands_a_pick_from_a_blocks_menu_in_the_bar_to_its_editor() {
    // On a phone the workspace's stacked bar shows the open block's own menu, the menu its
    // child's status carries: File details picked there goes to the checklist's editor as a pick
    // from its child's menu (`shell-message.run-action`, `Children::run_action_of`), which asks for its
    // details, and the workspace, its placer, shows them in a sheet.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    host.wait("#checklist.add");
    host.run(&["resize", "390x844"]);
    host.run(&["pause", "600"]);
    host.click("#dock.menu");
    host.click("#dock.menu.child.editor.details");
    host.wait("#workspace.details.rename");
    host.wait("#sheet.handle");
    host.close();
}
