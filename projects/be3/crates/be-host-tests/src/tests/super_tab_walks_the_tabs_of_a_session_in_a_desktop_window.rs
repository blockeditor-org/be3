use super::*;

#[test]
fn super_tab_walks_the_tabs_of_a_session_in_a_desktop_window() {
    // A session the desktop's Apps panel opens is a window of the desktop's, whose dock the
    // workspace's joins: the desktop walks the workspace's tabs on its own Super+Tab, taken ahead
    // of the text that has the keyboard, and leaves Ctrl+Tab to what has it.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.wait("Tab \"Two\" selected");
    host.click("#text.surface");
    host.type_text("typed");
    host.wait("typed");
    // Pointed at the window's frame, a view of the desktop's beside its main one, the desktop still
    // takes its chords from the text that has the keyboard.
    host.run(&["move", "Tab \"Session 1\""]);
    host.run(&["settle"]);
    host.key("super+tab");
    host.wait("Tab \"One\" selected");
    host.key("super+shift+tab");
    host.wait("Tab \"My files\" selected");
    host.close();
}
