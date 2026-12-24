use super::*;

/// The Apps panels open, by where they are.
fn panels(host: &mut HostTest) -> Vec<String> {
    let tree = host.tree();
    let shown = tree
        .lines()
        .filter(|line| line.contains("#desktop.apps.panel"));
    shown
        .filter_map(|line| Some(line.split_once(" at ")?.1.to_owned()))
        .collect()
}

fn top(panels: &[String]) -> f32 {
    let [panel] = panels else {
        panic!("one panel is open: {panels:?}");
    };
    let at = panel.split(' ').next().and_then(|at| at.split_once(','));
    at.and_then(|(_, y)| y.parse().ok()).expect("a place")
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
    host.run(&["down", "19,701"]);
    host.run(&["move", "19,400"]);
    host.run(&["move", "700,300", "in", &second]);
    host.run(&["move", "400,4", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["move", "700,300", "in", &second]);
    host.run(&["settle"]);

    host.key("Super");
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    let own = panels(&mut host);
    assert!(top(&own) > 60.0, "at the foot's bar: {own:?}");
    host.key("Super");
    host.gone("#desktop.apps.panel");

    // The dragged one's button, past its grip.
    let tree = host.tree();
    let along_top = tree
        .lines()
        .filter(|line| line.contains("Button \"Apps\""))
        .filter_map(|line| line.split_once(" at ")?.1.split(' ').next())
        .find(|at| at.ends_with(",4"))
        .unwrap_or_else(|| panic!("an Apps button along the top: {tree}"));
    let x: f32 = along_top.trim_end_matches(",4").parse().expect("a place");
    let button = format!("{},19", x + 15.0);
    host.run(&["click", &button, "in", &second]);
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    let moved = panels(&mut host);
    assert!(top(&moved) < 60.0, "under the bar along the top: {moved:?}");
    host.key("Super");
    host.gone("#desktop.apps.panel");
    host.close();
}
