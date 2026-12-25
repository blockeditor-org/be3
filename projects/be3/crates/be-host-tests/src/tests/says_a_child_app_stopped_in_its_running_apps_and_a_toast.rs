use super::*;

const CRASHED: &str = "It was crashed from be-host's Running Apps panel.";

#[test]
fn says_a_child_app_stopped_in_its_running_apps_and_a_toast() {
    // The files' app crashed in the root's Running Apps: a toast of the root's own says it
    // stopped, as the session's app's does, and the files open again.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.file-tree");
    host.run(&["settle"]);
    host.click("#debug.apps.crash.be3.file-tree");
    host.wait(&format!("stopped: {CRASHED}"));
    host.wait("#file-tree.host-menu");
    host.wait("#debug.apps.crash.be3.file-tree");
    host.close();
}
