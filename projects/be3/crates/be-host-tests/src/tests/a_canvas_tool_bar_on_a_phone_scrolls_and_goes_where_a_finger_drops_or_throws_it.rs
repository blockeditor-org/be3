use super::*;

const BAR: &str = "GenericContainer #infinite-canvas.dock at";
const GRIP: &str = "#infinite-canvas.dock.grip";

#[test]
fn a_canvas_tool_bar_on_a_phone_scrolls_and_goes_where_a_finger_drops_or_throws_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.run(&["resize", "390x844"]);
    host.run(&["settle"]);
    host.snapshot("a_canvas_on_a_phone");
    let bar = host.place(BAR);
    assert!(
        bar.0 >= 0.0 && bar.0 + bar.2 <= 390.0,
        "the bar is no longer than the screen: {bar:?}"
    );

    let y = bar.1 + bar.3 / 2.0;
    drags(&mut host, (330.0, y), (130.0, y), 20);
    host.snapshot("a_canvas_tool_bar_swiped_along_on_a_phone");
    drags(&mut host, (130.0, y), (380.0, y), 20);

    let grip = centre(&mut host);
    drags(&mut host, grip, (5.0, 420.0), 20);
    let left = host.place(BAR);
    assert!(
        left.0 == 0.0 && left.2 < left.3,
        "the bar docks upright at the left edge: {left:?}"
    );
    host.snapshot("a_canvas_tool_bar_dragged_by_a_finger_to_the_left_edge_on_a_phone");

    // Both let go nearer to the left edge than to the right one.
    let released = (150.0, 270.0);
    let grip = centre(&mut host);
    drags(&mut host, grip, released, 40);
    let carried = host.place(BAR);
    assert!(
        carried.0 < 100.0 && carried.2 < carried.3,
        "a bar carried slowly goes to the edge it is let go by: {carried:?}"
    );
    let grip = centre(&mut host);
    drags(&mut host, grip, released, 4);
    let thrown = host.place(BAR);
    assert!(
        thrown.0 > 300.0 && thrown.2 < thrown.3,
        "a bar thrown goes to the edge it flies to: {thrown:?}"
    );
    host.snapshot("a_canvas_tool_bar_thrown_on_a_phone");

    let grip = centre(&mut host);
    host.run(&["touch", "down", &format!("0={},{}", grip.0, grip.1)]);
    host.run(&["touch", "move", &format!("0={},{}", grip.0 - 60.0, grip.1)]);
    host.run(&["touch", "move", "0=20,300"]);
    host.run(&["back"]);
    host.run(&["touch", "move", "0=10,300"]);
    host.run(&["touch", "up"]);
    host.run(&["pause", "1000"]);
    host.run(&["settle"]);
    assert_eq!(
        host.place(BAR),
        thrown,
        "Back puts a bar carried back where it was, and stays in the canvas"
    );

    host.run(&["resize", "844x390"]);
    host.run(&["settle"]);
    let (x, _) = centre(&mut host);
    drags(&mut host, (x, 340.0), (x, 80.0), 20);
    let last = host.place("#infinite-canvas.dock.ignore-touch");
    assert!(
        last.0 > 700.0 && last.1 + last.3 <= 390.0,
        "a bar longer than a phone on its side is high scrolls to its end: {last:?}"
    );
    host.snapshot("a_canvas_tool_bar_on_a_phone_on_its_side");
    host.close();
}

fn centre(host: &mut HostTest) -> (f32, f32) {
    let grip = host.place(GRIP);
    (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0)
}

/// A finger put down at `from` and drawn to `to` in `steps` moves, 16 ms apart.
fn drags(host: &mut HostTest, from: (f32, f32), to: (f32, f32), steps: usize) {
    let at = |step: usize| {
        let share = step as f32 / steps as f32;
        let (x, y) = (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
        );
        format!("0={x},{y}")
    };
    host.run(&["touch", "down", &at(0)]);
    for step in 1..=steps {
        host.run(&["pause", "16"]);
        host.run(&["touch", "move", &at(step)]);
    }
    host.run(&["touch", "up"]);
    host.run(&["pause", "1000"]);
    host.run(&["settle"]);
}
