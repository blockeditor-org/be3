use super::*;

#[test]
fn a_program_window_that_minimized_itself_comes_back_from_its_chip() {
    // The test program minimizes itself on M, which reaches the desktop as its status: its window
    // goes from the screen and its chip stays on the Windows bar. A press on the chip brings the
    // window back where it was.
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
    let shown = host.place("#workspace.window");
    host.key("m");
    host.wait("Button \"Pressed — Test window\" description=\"Hidden\"");
    host.run(&["settle"]);
    host.gone("#workspace.window");
    host.click("Button \"Pressed — Test window\"");
    host.wait("#workspace.window");
    host.run(&["settle"]);
    assert_eq!(
        host.place("#workspace.window"),
        shown,
        "the window comes back where it was"
    );
    host.close();
}
