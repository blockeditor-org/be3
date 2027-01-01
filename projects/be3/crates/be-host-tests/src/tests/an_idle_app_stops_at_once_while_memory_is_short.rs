use super::*;

#[test]
fn an_idle_app_stops_at_once_while_memory_is_short() {
    // Closing the one text's tab leaves its app idling, which runs on for half a minute
    // (`an_app_with_no_editor_open_stops_once_idle_for_a_while`); once be-host says its system
    // is short of memory it stops at once, with the clock stopped. The Running Apps panel lists
    // what runs.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("Button \"Close tab\"");
    host.wait("Tab \"My files\" selected");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.kill.be3.text");
    host.press_memory(true);
    host.gone("#debug.apps.kill.be3.text");
    host.close();
}
