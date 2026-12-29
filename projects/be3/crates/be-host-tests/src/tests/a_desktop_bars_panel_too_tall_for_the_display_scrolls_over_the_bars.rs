use super::*;

/// What a bar opens keeps between the display's top and its bars, and scrolls there to its end.
#[test]
fn a_desktop_bars_panel_too_tall_for_the_display_scrolls_over_the_bars() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x160"),
        ..Options::default()
    });
    host.click("#desktop.status");
    host.wait("#desktop.quick");
    host.run(&["settle"]);
    host.run(&["find", "#desktop.power.lock", "reveal"]);
    host.run(&["settle"]);

    let (_, foot, ..) = host.place("#desktop.bar.status");
    let tree = host.tree();
    let lines: Vec<&str> = tree.lines().collect();
    let dialog = lines
        .iter()
        .position(|line| line.contains("Dialog \"Quick settings\""));
    let panel = dialog.and_then(|at| place_in(lines[at - 1]));
    let [_, top, _, height] = panel.expect("the panel scrolls what it holds");
    assert!(
        top >= 0.0 && top + height <= foot,
        "the panel is between the display's top and the bar at {foot}:\n{tree}"
    );
    let (_, y, _, last) = host.place("#desktop.power.lock");
    let (_, first, ..) = host.place("#desktop.quick");
    assert!(
        first < top && y + last <= top + height,
        "and shows its end once scrolled there:\n{tree}"
    );
    host.snapshot("a_desktop_bars_panel_too_tall_for_the_display_scrolls_over_the_bars");
    host.close();
}
