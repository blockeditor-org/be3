use super::*;

#[test]
fn a_field_tapped_in_a_program_opens_the_on_screen_keyboard() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        // Its tablet has no keyboard attached.
        epaper: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.run(&["settle"]);
    // The test program is a text field from T on.
    host.key("t");
    host.run(&["settle"]);
    host.run(&["tap", "#workspace.window"]);
    host.wait("#keyboard.close");
    host.run(&["tap", "Button \"a\""]);
    host.wait("Button \"Typed — Test window\"");
    host.close();
}
