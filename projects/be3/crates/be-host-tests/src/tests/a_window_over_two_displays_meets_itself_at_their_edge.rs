use super::*;

/// The root's dock is laid out once over the displays and drawn on each at its own scale, so a
/// window over two of them shows its near side on one and goes on at the same height on the other.
#[test]
fn a_window_over_two_displays_meets_itself_at_their_edge() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("700x500,500x500@1.5"),
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    host.click("52,480");
    host.run(&["settle"]);
    host.click("#desktop.apps.sessions.new");
    host.run(&["settle"]);
    let grip = host
        .tree()
        .split_whitespace()
        .rfind(|word| word.starts_with("#dock.window.grip."))
        .expect("the new session opens in a window with a grip")
        .to_owned();
    host.run(&["down", &grip]);
    host.run(&["move", "300,80"]);
    host.run(&["move", "400,100"]);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.pause(1000);
    host.record();
    host.snapshot("a_window_over_two_displays_on_the_first");
    host.paint_window(&second);
    host.snapshot("a_window_over_two_displays_on_the_second");
    host.close();
}
