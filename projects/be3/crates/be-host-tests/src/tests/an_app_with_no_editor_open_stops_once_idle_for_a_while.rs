use super::*;

#[test]
fn an_app_with_no_editor_open_stops_once_idle_for_a_while() {
    // Closing the one text's tab leaves its app running with no editor open, so a text opened
    // again soon finds it running; once idle for half a minute it stops, as be-host's runtime
    // stopped its own. The Running Apps panel lists what runs.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("Button \"Close tab\"");
    host.wait("Tab \"My files\" selected");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.kill.be3.text");
    host.pause(20_000);
    host.wait("#debug.apps.kill.be3.text");
    host.pause(15_000);
    host.gone("#debug.apps.kill.be3.text");
    host.close();
}
