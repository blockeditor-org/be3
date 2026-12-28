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
fn on_a_phone_short_swipes_that_slow_down_go_through_the_settings_and_their_pages() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_settings(&mut host);
    host.pause(600);
    host.click("#settings.display");
    host.wait("#display.theme");
    host.pause(600);
    swipe_title(&mut host, 1.0);
    host.wait("#settings.input");
    swipe_title(&mut host, -1.0);
    host.wait("#display.theme");
    swipe_title(&mut host, 1.0);
    host.click("#settings.input");
    host.wait("Button \"Input\"");
    host.pause(600);
    swipe_title(&mut host, -0.25);
    host.wait("Button \"Input\"");
    swipe_title(&mut host, 0.6);
    host.wait("#settings.input");
    swipe_title(&mut host, -0.6);
    host.gone("#settings.input");
    swipe_title(&mut host, -1.25);
    host.wait("#display.theme");
    host.close();
}
