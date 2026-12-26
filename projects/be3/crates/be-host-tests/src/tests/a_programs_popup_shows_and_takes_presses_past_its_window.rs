use super::*;

#[test]
fn a_programs_popup_shows_and_takes_presses_past_its_window() {
    // The test program opens its popup on P, 10 pixels above its window's bottom edge and
    // reaching 70 below it. The root draws what the window draws past its place over what
    // placed it and every other window, so the popup shows outside the window, and a press
    // there reaches the popup, which the program says by renaming itself.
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
    host.key("p");
    host.run(&["settle"]);
    let window = host.place("#workspace.window");
    // Another program window opens over it, offset down and right, across part of the popup:
    // the popup shows and takes presses over every window, as an anchored view escapes its own.
    host.open_test_window("Second window");
    host.wait("Button \"Be tool wayland window — Second window\"");
    host.run(&["settle"]);
    host.snapshot("a_programs_popup_shows_past_its_window");
    let below = format!("{},{}", window.0 + 80.0, window.1 + window.3 + 20.0);
    host.run(&["click", &below]);
    host.wait("Button \"Popped — Test window\"");
    // The press closed the popup, and the window kept the keyboard throughout.
    host.run(&["settle"]);
    host.key("a");
    host.wait("Button \"Typed — Test window\"");
    host.run(&["settle"]);
    // A press between two popups reaches what is under them: the window that opened over it.
    host.key("p");
    host.key("p");
    host.run(&["settle"]);
    let between = format!("{},{}", window.0 + 150.0, window.1 + window.3 + 20.0);
    host.run(&["click", &between]);
    host.wait("Button \"Pressed — Second window\"");
    host.close();
}
