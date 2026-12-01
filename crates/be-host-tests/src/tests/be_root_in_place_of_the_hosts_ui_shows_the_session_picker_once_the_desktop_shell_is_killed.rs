use super::*;

/// Kills the desktop shell from the host menu's Running Apps, which shows the session picker,
/// painted as `painted`; keeping the session brings the desktop back.
fn kill_the_desktop_shell(host: &mut HostTest, painted: &str) {
    host.click("#desktop.apps");
    host.click("#desktop.apps.menu");
    host.click("#host.menu.panel.Apps");
    // It lists every app the host staged, and how each it runs is, as the root hears it change.
    host.wait("Heading \"Staged (4)\"");
    host.wait("Label value=\"running\"");
    host.click("#debug.apps.kill.be3.desktop");
    host.wait("#sessions.keep");
    host.gone("#desktop.apps");
    host.snapshot(painted);
    host.click("#sessions.keep");
    host.wait("#desktop.apps");
}

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_the_session_picker_once_the_desktop_shell_is_killed() {
    // The root's Running Apps lists the apps it runs and those its host staged: killing the desktop shell there shows the
    // session picker, and keeping the session starts it again.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.run(&["settle"]);
    kill_the_desktop_shell(
        &mut host,
        "be_root_shows_the_session_picker_once_its_shell_is_killed",
    );
    host.close();
}
