use super::*;

#[test]
fn a_programs_own_title_bar_moves_and_resizes_its_window() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    let place = host.place("#workspace.window");
    let at = (place.0 + 40.0, place.1 + 40.0);
    let drag = |host: &mut HostTest, key: &str, from: (f32, f32), by: (f32, f32)| {
        let to = |step: f32| format!("{},{}", from.0 + by.0 * step, from.1 + by.1 * step);
        host.key(key);
        host.run(&["settle"]);
        host.run(&["down", &to(0.0)]);
        host.run(&["settle"]);
        host.run(&["move", &to(0.5)]);
        host.run(&["move", &to(1.0)]);
        host.run(&["up"]);
        host.run(&["settle"]);
    };

    // The test program asks to be moved by the next press on G, and to be resized by its bottom
    // right corner on R.
    drag(&mut host, "g", at, (60.0, 30.0));
    let moved = host.place("#workspace.window");
    assert_eq!(
        moved,
        (place.0 + 60.0, place.1 + 30.0, place.2, place.3),
        "the window goes with the pointer"
    );
    let at = (at.0 + 60.0, at.1 + 30.0);
    drag(&mut host, "r", at, (50.0, 20.0));
    let resized = host.place("#workspace.window");
    assert_eq!(
        resized,
        (moved.0, moved.1, moved.2 + 50.0, moved.3 + 20.0),
        "its corner goes with the pointer"
    );
    // A finger moves it as the mouse does.
    host.key("g");
    host.run(&["settle"]);
    let finger = |step: f32| format!("0={},{}", at.0 - 40.0 * step, at.1);
    host.run(&["touch", "down", &finger(0.0)]);
    host.run(&["settle"]);
    host.run(&["touch", "move", &finger(0.5)]);
    host.run(&["touch", "move", &finger(1.0)]);
    host.run(&["touch", "up"]);
    host.run(&["settle"]);
    let touched = host.place("#workspace.window");
    assert_eq!(
        touched,
        (resized.0 - 40.0, resized.1, resized.2, resized.3),
        "the window goes with the finger"
    );
    // The press was over with each: the next is the program's.
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.key("a");
    host.wait("Button \"Typed — Test window\"");
    host.close();
}
