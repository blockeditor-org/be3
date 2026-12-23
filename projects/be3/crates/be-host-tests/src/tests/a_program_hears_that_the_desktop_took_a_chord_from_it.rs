use super::*;

#[test]
fn a_program_hears_that_the_desktop_took_a_chord_from_it() {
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
    // Super+Up maximizes the window, which keeps the keyboard: Super's release is no lone tap,
    // as that would open a program's launcher.
    host.key("super+Up");
    host.run(&["settle"]);
    host.gone("Button \"Tapped — Test window\"");
    host.run(&["keydown", "Alt"]);
    host.run(&["keyup", "Alt"]);
    host.wait("Button \"Tapped — Test window\"");
    host.close();
}
