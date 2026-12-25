use super::*;

#[test]
fn a_program_locks_the_pointer_until_super_escape_takes_it_back() {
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
    // The test program locks the pointer on L, and the host holds the platform's for it.
    host.key("l");
    host.wait("Button \"Locked — Test window\"");
    host.run(&["settle"]);
    assert!(host.run(&["state"]).contains("pointer locked yes"));
    host.run(&["motion", "5", "0"]);
    host.wait("Button \"Moved — Test window\"");
    host.key("super+Escape");
    host.wait("Button \"Unlocked — Test window\"");
    host.run(&["settle"]);
    assert!(host.run(&["state"]).contains("pointer locked no"));
    // It keeps the keyboard, and has its lock again once it is pressed.
    host.key("a");
    host.wait("Button \"Typed — Test window\"");
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.run(&["settle"]);
    assert!(host.run(&["state"]).contains("pointer locked yes"));
    host.close();
}
