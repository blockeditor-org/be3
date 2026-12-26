use super::*;

/// A wait for what an app that stopped will not show fails as soon as it is slow, naming the app,
/// not once the whole wait runs out: here for the files, which went with the session's app.
#[test]
#[should_panic(expected = "an app stopped: be3.workspace-ui stopped: It was crashed")]
fn names_an_app_that_stopped_while_a_wait_ran() {
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.click("#debug.apps.crash.be3.workspace-ui");
    host.wait("#sessions.keep");
    host.wait("#file-tree.host-menu");
}
