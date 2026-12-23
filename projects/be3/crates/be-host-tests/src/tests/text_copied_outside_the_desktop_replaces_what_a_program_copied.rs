use super::*;

#[test]
fn text_copied_outside_the_desktop_replaces_what_a_program_copied() {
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
    // The test program copies a text on C, which the host reads into the platform's clipboard.
    host.key("c");
    host.wait("Button \"Copied — Test window\"");
    host.run(&["settle"]);
    assert!(host.run(&["clipboard"]).contains("copied in the program"));
    host.run(&["blur"]);
    host.run(&["clipboard", "copied outside"]);
    host.run(&["focus"]);
    host.wait("Button \"Replaced — Test window\"");
    host.close();
}
