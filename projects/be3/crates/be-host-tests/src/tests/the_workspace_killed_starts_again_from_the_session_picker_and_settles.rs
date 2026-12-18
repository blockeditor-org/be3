use super::*;

#[test]
fn the_workspace_killed_starts_again_from_the_session_picker_and_settles() {
    // The session's app, the workspace, killed from the root's Running Apps ends the session:
    // the root asks which session to show, and keeping this one lets go of the instance and
    // opens the block's editor in a new one, which describes itself again, settles and works.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.kill.be3.workspace-ui");
    host.run(&["settle"]);
    host.click("#debug.apps.kill.be3.workspace-ui");
    host.wait("#sessions.keep");
    host.gone("Pane \"Files\"");
    host.click("#sessions.keep");
    host.gone("#sessions.keep");
    host.wait("Pane \"Files\"");
    host.run(&["settle"]);
    add_to_my_files(&mut host, "Text");
    host.close();
}
