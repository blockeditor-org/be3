use super::*;

/// Opens a new session from the desktop's Apps panel, pressed by name.
fn new_session(host: &mut HostTest) {
    host.click("#desktop.apps");
    host.run(&["settle"]);
    host.click("#desktop.apps.sessions.new");
    host.run(&["settle"]);
}

#[test]
fn be_root_in_place_of_the_hosts_ui_floats_a_window_the_desktop_opens() {
    // The desktop's Apps panel opens a session in a window of its own, pressed by name: a tab
    // of the desktop's dock window, whose workspace's dock joins the window's, its Files,
    // Settings and History tabs and its editors' area in it. The root floats the windows the
    // desktop opens.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    new_session(&mut host);
    host.snapshot("be_root_floats_a_window_the_desktop_opens");
    host.close();
}
