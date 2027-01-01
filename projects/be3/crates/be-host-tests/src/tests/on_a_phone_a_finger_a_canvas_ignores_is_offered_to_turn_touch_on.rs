use super::*;

const TOGGLE: &str = "#infinite-canvas.dock.ignore-touch";
const NOTICE: &str = "Touch is ignored on this device";

/// How many shapes are on the canvas.
fn shapes(host: &mut HostTest) -> usize {
    let tree = host.tree();
    tree.matches("#infinite-canvas.entity.").count()
}

fn ignore_touch(host: &mut HostTest) {
    host.run(&["find", TOGGLE, "reveal"]);
    host.click(TOGGLE);
    host.wait("Button \"Ignore touch\" toggled=True");
}

/// A finger draws from `from` down and to the right.
fn draw(host: &mut HostTest, from: (f32, f32)) {
    let at = |by: f32| format!("0={},{}", from.0 + by, from.1 + by);
    host.run(&["touch", "down", &at(0.0)]);
    for step in 1..=4 {
        host.run(&["touch", "move", &at(20.0 * step as f32)]);
    }
    host.run(&["touch", "up"]);
    host.run(&["settle"]);
}

/// Only while no pen has been in reach: a hand resting beside one is ignored in silence.
#[test]
fn on_a_phone_a_finger_a_canvas_ignores_is_offered_to_turn_touch_on() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.become_a_phone("390x844");
    host.run(&["settle"]);
    ignore_touch(&mut host);
    assert!(!host.tree().contains(NOTICE), "nothing was ignored yet");

    host.run(&["find", "#infinite-canvas.dock.tool.Rectangle", "reveal"]);
    host.click("#infinite-canvas.dock.tool.Rectangle");
    draw(&mut host, (100.0, 380.0));
    draw(&mut host, (150.0, 420.0));
    assert_eq!(shapes(&mut host), 0, "touch is ignored");
    // It slides in from the side.
    host.run(&["pause", "1000"]);
    let tree = host.tree();
    let said = tree
        .lines()
        .filter(|line| line.contains("Button \"Turn touch on\""));
    assert_eq!(said.count(), 1, "one notice says so:\n{tree}");
    host.snapshot("a_canvas_that_ignored_a_finger_on_a_phone");

    host.click("Button \"Turn touch on\"");
    host.wait("Button \"Ignore touch\" toggled=False");
    host.run(&["pause", "1000"]);
    assert!(!host.tree().contains(NOTICE));
    draw(&mut host, (100.0, 380.0));
    assert_eq!(shapes(&mut host), 1, "the next finger draws");

    ignore_touch(&mut host);
    host.run(&["pen", "move", "200,500"]);
    host.run(&["pen", "leave"]);
    draw(&mut host, (100.0, 520.0));
    assert_eq!(shapes(&mut host), 1);
    assert!(
        !host.tree().contains(NOTICE),
        "beside a pen that hovered nothing is said"
    );
    host.close();
}
