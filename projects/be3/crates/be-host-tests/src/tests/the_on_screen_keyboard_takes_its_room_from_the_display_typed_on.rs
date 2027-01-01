use super::*;

const SEARCH: &str = "#file-tree.search";

/// Where the Apps button is on each display's bar, the first's first.
fn bars(host: &mut HostTest) -> [String; 2] {
    let tree = host.tree();
    let bars: Vec<String> = tree
        .lines()
        .filter(|line| line.contains("#desktop.apps at "))
        .map(|line| line.trim().to_owned())
        .collect();
    bars.try_into()
        .unwrap_or_else(|_| panic!("a bar on each display: {tree}"))
}

/// With the desktop on two displays, a field tapped on the second opens the on-screen keyboard
/// there, and that display's shell is drawn in the room it leaves; the first keeps all of its own.
#[test]
fn the_on_screen_keyboard_takes_its_room_from_the_display_typed_on() {
    let mut host = HostTest::start(Options {
        desktop: true,
        epaper: true,
        displays: Some("1100x720,800x600"),
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    // The first display's Apps button, both displays' bars having one.
    host.run(&["tap", "52,700"]);
    host.run(&["settle"]);
    host.run(&["tap", "#desktop.apps.sessions.new"]);
    host.wait(SEARCH);
    host.run(&["settle"]);
    let grip = host
        .tree()
        .split_whitespace()
        .rfind(|word| word.starts_with("#dock.window.grip."))
        .expect("the new session opens in a window with a grip")
        .to_owned();
    host.run(&["down", &grip]);
    host.run(&["move", "1000,200"]);
    host.run(&["move", "100,100", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["settle"]);

    let before = bars(&mut host);
    // The window is as wide as that display, which has the files behind a button.
    let tree = host.tree();
    let files = tree
        .split_whitespace()
        .find(|word| word.starts_with("#dock.") && word.ends_with(".beside"))
        .expect("the window's bar has a button for the files")
        .to_owned();
    for pressed in [files.as_str(), SEARCH, "#picker.search"] {
        let (x, y, width, height) = host.place(pressed);
        let at = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
        host.run(&["tap", &at, "in", &second]);
        host.run(&["settle"]);
    }
    let after = bars(&mut host);
    assert_ne!(
        after[1], before[1],
        "the second display's bar moves above the keyboard"
    );
    assert_eq!(
        after[0], before[0],
        "the first display, with no keyboard on it, stays as it was"
    );
    host.paint_window(&second);
    host.snapshot("the_on_screen_keyboard_takes_its_room_from_the_display_typed_on");
    host.close();
}
