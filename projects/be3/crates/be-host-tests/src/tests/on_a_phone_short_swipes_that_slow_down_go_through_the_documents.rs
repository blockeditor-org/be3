use super::*;

/// A finger that swiped a phone's bar, as recorded: how far it had come how long after the move
/// before, in points and milliseconds. It nearly stands still as it lifts, and twitches back.
const FINGER: [(f32, u32); 6] = [
    (0.0, 57),
    (27.0, 8),
    (59.0, 17),
    (72.0, 16),
    (76.0, 17),
    (74.0, 7),
];

/// Swipes the title `by` as far as that finger did, to the left if it is less than none.
fn swipe_title(host: &mut HostTest, by: f32) {
    let (left, top, width, height) = host.place("#dock.switch");
    let (from, y) = (left + width / 2.0, top + height / 2.0);
    host.run(&["touch", "down", &format!("0={from},{y}")]);
    for (points, after) in FINGER {
        host.pause(after);
        let at = from + by * points;
        host.run(&["touch", "move", &format!("0={at},{y}")]);
    }
    host.run(&["touch", "up"]);
    host.pause(600);
}

#[test]
fn on_a_phone_short_swipes_that_slow_down_go_through_the_documents() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two", "Three"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    for shown in ["One", "Two +1"] {
        host.run(&["click", &format!("Tab \"{shown}\""), "right"]);
        host.click("MenuItem \"Add next tab to this tab\"");
    }
    host.wait("Tab \"Three +2\" selected");
    host.become_a_phone("390x844");
    host.wait("Button \"Three\" #dock.switch");
    host.pause(600);
    for (by, shown) in [
        (1.0, "Two"),
        (1.0, "One"),
        (-0.25, "One"),
        (-0.6, "Two"),
        (0.6, "One"),
        (-1.0, "Two"),
        (-1.25, "Three"),
    ] {
        swipe_title(&mut host, by);
        host.wait(&format!("Button \"{shown}\" #dock.switch"));
    }
    host.close();
}
