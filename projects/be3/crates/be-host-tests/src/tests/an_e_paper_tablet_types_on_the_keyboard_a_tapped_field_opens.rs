use super::*;

/// The desktop as the PineNote runs it: with no keyboard attached, a field focused as its view
/// opens (the Apps panel's search, the files' filter) leaves the on-screen keyboard closed, and
/// tapping one opens it, whose keys type into it, in the E-paper theme.
#[test]
fn an_e_paper_tablet_types_on_the_keyboard_a_tapped_field_opens() {
    let mut host = HostTest::start(Options {
        desktop: true,
        epaper: true,
        ..Options::default()
    });
    host.run(&["tap", "#desktop.apps"]);
    host.run(&["settle"]);
    host.gone("#keyboard.close");
    host.run(&["tap", "#desktop.apps.sessions.new"]);
    host.wait("TextInput \"Filter files\"");
    host.gone("#keyboard.close");
    host.run(&["tap", "TextInput \"Filter files\""]);
    host.wait("#keyboard.close");
    for key in ["t", "e", "a"] {
        host.run(&["tap", &format!("Button \"{key}\"")]);
    }
    host.wait("TextInput \"Filter files\" value=\"tea\" focused");
    host.snapshot("an_e_paper_tablet_types_on_the_on_screen_keyboard");

    host.run(&["tap", "#keyboard.close"]);
    host.gone("#keyboard.close");
    host.close();
}
