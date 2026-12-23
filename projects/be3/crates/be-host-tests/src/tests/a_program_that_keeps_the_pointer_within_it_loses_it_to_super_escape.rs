use super::*;

#[test]
fn a_program_that_keeps_the_pointer_within_it_loses_it_to_super_escape() {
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
    // The test program keeps the pointer within its window on O.
    host.key("o");
    host.wait("Button \"Locked — Test window\"");
    host.run(&["settle"]);
    assert!(host.run(&["state"]).contains("pointer locked no"));
    host.key("super+Escape");
    host.wait("Button \"Unlocked — Test window\"");
    host.close();
}
