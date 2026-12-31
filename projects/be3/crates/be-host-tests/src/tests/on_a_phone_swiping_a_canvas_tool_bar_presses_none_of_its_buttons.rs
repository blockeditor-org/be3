use super::*;

const TOGGLE: &str = "#infinite-canvas.dock.ignore-touch";
const OFF: &str = "Button \"Ignore touch\" toggled=False";

/// A finger goes along the bar from `from` by `by` points, in `steps` moves 8 ms apart.
fn swipe(host: &mut HostTest, from: (f32, f32), by: f32, steps: usize) {
    host.run(&["touch", "down", &format!("0={},{}", from.0, from.1)]);
    for step in 1..=steps {
        let x = from.0 + by * step as f32 / steps as f32;
        host.run(&["--no-settle", "pause", "8"]);
        host.run(&["touch", "move", &format!("0={x},{}", from.1)]);
    }
    host.run(&["touch", "up"]);
}

/// The last button of the bar is the one a swipe to its end lands on: neither the swipe, one that
/// goes on past the end, nor a finger that stops the bar as it glides presses it.
#[test]
fn on_a_phone_swiping_a_canvas_tool_bar_presses_none_of_its_buttons() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.become_a_phone("390x844");
    host.run(&["find", TOGGLE, "reveal"]);
    host.run(&["settle"]);
    let place = host.place(TOGGLE);
    let at = (place.0 + place.2 / 2.0, place.1 + place.3 / 2.0);

    for by in [-16.0, 16.0, -60.0] {
        swipe(&mut host, at, by, 4);
        host.run(&["pause", "1000"]);
        host.run(&["settle"]);
        let tree = host.tree();
        assert!(tree.contains(OFF), "a swipe by {by} pressed it:\n{tree}");
        host.run(&["find", TOGGLE, "reveal"]);
        host.run(&["settle"]);
    }

    // Back at its start, thrown to its end, and stopped there as it glides.
    swipe(&mut host, (100.0, at.1), 250.0, 6);
    host.run(&["pause", "1000"]);
    host.run(&["settle"]);
    swipe(&mut host, (330.0, at.1), -200.0, 4);
    host.run(&["--no-settle", "pause", "48"]);
    let gliding = host.run(&["--no-settle", "find", TOGGLE]);
    let stop = format!("0={},{}", at.0, at.1);
    host.run(&["--no-settle", "touch", "down", &stop]);
    host.run(&["--no-settle", "pause", "32"]);
    host.run(&["--no-settle", "touch", "up"]);
    host.run(&["pause", "1000"]);
    host.run(&["settle"]);
    assert_ne!(
        host.run(&["find", TOGGLE]),
        gliding,
        "the bar was gliding as the finger landed"
    );
    let tree = host.tree();
    assert!(
        tree.contains(OFF),
        "a finger that stops the bar pressed it:\n{tree}"
    );
    host.close();
}
