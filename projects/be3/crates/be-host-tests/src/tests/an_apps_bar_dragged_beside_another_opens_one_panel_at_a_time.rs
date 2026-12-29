use super::*;

/// What the second display shows of `target`, by where it is there.
fn second_shows(host: &mut HostTest, target: &str) -> Vec<[f32; 4]> {
    let tree = host.tree();
    let (_, second) = tree
        .split_once("Pane \"Desktop\" at 0,0 size 800x600")
        .unwrap_or_else(|| panic!("the second display is described after the first: {tree}"));
    let shown = second.lines().filter(|line| line.contains(target));
    shown.filter_map(place_in).collect()
}

/// The one Apps panel open, by where it is: from its top to its foot.
fn panel(host: &mut HostTest) -> (f32, f32) {
    let panels = second_shows(host, "#desktop.apps.panel ");
    let [[_, top, _, height]] = panels[..] else {
        panic!("one panel is open: {panels:?}");
    };
    (top, top + height)
}

/// With the first display's Apps bar along the top of the second, which has its own at the foot,
/// Super opens the second's own, and each bar's button only its own.
#[test]
fn an_apps_bar_dragged_beside_another_opens_one_panel_at_a_time() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x720,800x600"),
        // Its Apps panel opens on a key once it is the programs' compositor.
        gpu: true,
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    let (x, y) = middle(desktop_bar_grip(&mut host, "apps"));
    host.run(&["down", &format!("{x},{y}")]);
    host.run(&["move", &format!("{x},400")]);
    host.run(&["move", "700,300", "in", &second]);
    host.run(&["move", "400,4", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["move", "700,300", "in", &second]);
    // It glides there from the first display.
    host.pause(1000);
    host.run(&["settle"]);
    let mut bars = second_shows(&mut host, "#desktop.bar.apps ");
    bars.sort_by(|one, other| one[1].total_cmp(&other[1]));
    let [[_, top, _, height], [_, foot, ..]] = bars[..] else {
        panic!("the second display has both Apps bars: {bars:?}");
    };
    let under_top = top + height;

    host.key("Super");
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    let own = panel(&mut host);
    assert!(
        (foot - 20.0..=foot).contains(&own.1),
        "over the bar at the foot: {own:?} {bars:?}"
    );
    host.key("Super");
    host.gone("#desktop.apps.panel");

    let buttons = second_shows(&mut host, "Button \"Apps\"");
    let along_top = buttons.iter().find(|[_, y, ..]| *y < under_top);
    let (x, y) = middle(*along_top.expect("the dragged bar has its button"));
    let button = format!("{x},{y}");
    host.run(&["click", &button, "in", &second]);
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    let moved = panel(&mut host);
    assert!(
        (under_top..=under_top + 20.0).contains(&moved.0),
        "under the bar along the top: {moved:?} {bars:?}"
    );
    host.key("Super");
    host.gone("#desktop.apps.panel");
    host.close();
}
