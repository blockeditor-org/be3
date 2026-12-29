use super::*;

/// The bars on each of the two displays by name, with their places in the display's own points.
fn bars(host: &mut HostTest) -> [Vec<(String, String)>; 2] {
    let tree = host.tree();
    let (first, second) = tree
        .split_once("Pane \"Desktop\" at 0,0 size 800x600")
        .unwrap_or_else(|| panic!("the second display is described after the first: {tree}"));
    [first, second].map(|display| {
        let shown = display.lines().filter_map(|line| {
            let (bar, place) = line.split_once("#desktop.bar.")?.1.split_once(" at ")?;
            Some((bar.to_owned(), place.to_owned()))
        });
        let mut shown: Vec<_> = shown.collect();
        shown.sort();
        shown
    })
}

/// Each display has its own three bars along its foot, and Super opens Apps on the display the
/// pointer is on. A bar dragged to another display joins that display's own there, and stays once
/// the desktop starts again.
#[test]
fn a_desktop_bar_dragged_to_another_display_stays_there_after_a_restart() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x720,800x600"),
        // Its Apps panel opens on a key once it is the programs' compositor.
        gpu: true,
        ..Options::default()
    });
    let kinds = |bars: &[(String, String)]| -> Vec<String> {
        bars.iter().map(|(bar, _)| bar.clone()).collect()
    };
    for shown in bars(&mut host) {
        assert_eq!(kinds(&shown), ["apps", "status", "windows"]);
    }
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    host.run(&["move", "400,300", "in", &second]);
    host.key("Super");
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    let (_, y, _, height) = host.place("#desktop.apps.panel");
    let [_, second_bars] = bars(&mut host);
    let place = format!(" at {}", second_bars[0].1);
    let [_, foot, ..] = place_in(&place).expect("a bar has a place");
    assert!(
        (foot - 20.0..=foot).contains(&(y + height)),
        "Apps opens over the second display's own bars: {y} {height} {second_bars:?}"
    );
    host.key("Super");
    host.gone("#desktop.apps.panel");

    // The first display's Status bar, by its grip, to the top of the second.
    let (x, y) = middle(desktop_bar_grip(&mut host, "status"));
    host.run(&["down", &format!("{x},{y}")]);
    host.run(&["move", &format!("{x},400")]);
    host.run(&["move", "400,300", "in", &second]);
    host.run(&["move", "400,4", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["settle"]);
    host.pause(1000);
    let moved = bars(&mut host);
    assert_eq!(kinds(&moved[0]), ["apps", "windows"]);
    assert_eq!(kinds(&moved[1]).len(), 4, "{moved:?}");
    host.paint_window(&second);
    host.snapshot("a_desktop_bar_dragged_to_another_display");

    host.restart();
    host.run(&["settle"]);
    assert_eq!(bars(&mut host), moved);
    host.close();
}
