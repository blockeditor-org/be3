use super::*;

#[test]
fn a_program_that_inhibits_shortcuts_hears_every_chord_until_super_escape() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.run(&["settle"]);
    // Nothing is held, so Super+Escape is the program's, as any key.
    host.key("super+Escape");
    host.wait("Button \"Typed — Test window\"");
    // The test program inhibits the desktop's shortcuts on K: F6, the root's own, and Alt+Tab, the
    // desktop's, reach it.
    host.key("k");
    host.wait("Button \"Inhibiting — Test window\"");
    host.run(&["settle"]);
    for chord in ["F6", "alt+Tab"] {
        host.key(chord);
        host.wait("Button \"Typed — Test window\"");
        host.click("#workspace.window");
        host.wait("Button \"Pressed — Test window\"");
        host.run(&["settle"]);
    }
    host.key("super+Escape");
    host.wait("Button \"Restored — Test window\"");
    host.run(&["settle"]);
    // The root has F6 again, which reaches the program no more: it moves the keyboard on.
    host.key("F6");
    host.run(&["settle"]);
    host.gone("Button \"Typed — Test window\"");
    // Pressed again, the program has every key again.
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.run(&["settle"]);
    host.key("F6");
    host.wait("Button \"Typed — Test window\"");
    host.close();
}
