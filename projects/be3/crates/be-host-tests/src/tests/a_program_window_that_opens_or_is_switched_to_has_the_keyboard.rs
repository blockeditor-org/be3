use super::*;

#[test]
fn a_program_window_that_opens_or_is_switched_to_has_the_keyboard() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    for title in ["Test window", "Other window"] {
        host.open_test_window(title);
        host.wait(&format!("Button \"Be tool wayland window — {title}\""));
        host.run(&["settle"]);
        host.key("a");
        host.wait(&format!("Button \"Typed — {title}\""));
    }
    host.wait("Button \"Left — Test window\"");
    host.key("alt+Tab");
    host.wait("Button \"Left — Other window\"");
    host.run(&["settle"]);
    host.key("a");
    host.wait("Button \"Typed — Test window\"");
    host.close();
}
