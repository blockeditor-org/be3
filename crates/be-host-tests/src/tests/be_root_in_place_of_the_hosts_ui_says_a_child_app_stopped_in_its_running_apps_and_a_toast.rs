use super::*;

const CRASHED: &str = "It was crashed from be-host's Running Apps panel.";

#[test]
fn be_root_in_place_of_the_hosts_ui_says_a_child_app_stopped_in_its_running_apps_and_a_toast() {
    // The root's Running Apps, open in the workspace, lists the apps it runs: the files' app
    // crashed there says why in its row as the root hears it stop (be-sdk-root's
    // `when_apps_change`), without the panel opening again, and a toast of the root's own says
    // it stopped, as the session's app's does.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.file-tree");
    host.run(&["settle"]);
    host.click("#debug.apps.crash.be3.file-tree");
    host.wait(&format!("Label value=\"{CRASHED}\""));
    host.wait(&format!("stopped: {CRASHED}"));
    host.close();
}
