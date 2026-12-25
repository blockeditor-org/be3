use super::*;

/// The root opens again what an app that stopped showed, so nothing a test waits for is missing:
/// it fails as its host closes.
#[test]
#[should_panic(expected = "an app stopped: be3.file-tree stopped: It was crashed")]
fn names_an_app_that_stopped_though_it_opened_again() {
    let mut host = HostTest::start(Options::default());
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.file-tree");
    host.run(&["settle"]);
    host.click("#debug.apps.crash.be3.file-tree");
    host.run(&["settle"]);
    host.wait("TreeItem \"My files\"");
    host.close();
}
