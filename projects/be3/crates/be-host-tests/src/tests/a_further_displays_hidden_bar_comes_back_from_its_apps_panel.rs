use super::*;

/// The Apps bars showing on both displays.
fn apps_bars(host: &mut HostTest) -> usize {
    host.tree().matches("#desktop.bar.apps").count()
}

/// Clicks `target`, which `window` shows, where a click by its name looks in the main one alone.
fn click_in(host: &mut HostTest, target: &str, window: &str) {
    let (x, y, width, height) = host.place(target);
    let middle = format!("{},{}", x + width / 2.0, y + height / 2.0);
    host.run(&["click", &middle, "in", window]);
}

/// Hidden from its grip's menu, the second display's Apps bar leaves the panel to open over the
/// middle of that display, whose button shows the bar again there alone.
#[test]
fn a_further_displays_hidden_bar_comes_back_from_its_apps_panel() {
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
    assert_eq!(apps_bars(&mut host), 2);
    host.run(&["click", "19,581", "in", &second]);
    host.wait("#grip.dock.bar.hide");
    host.run(&["settle"]);
    click_in(&mut host, "#grip.dock.bar.hide", &second);
    host.gone("#grip.dock.bar.hide");
    host.run(&["settle"]);
    assert_eq!(apps_bars(&mut host), 1, "the first display keeps its own");

    host.run(&["move", "400,300", "in", &second]);
    host.key("Super");
    host.wait("#desktop.apps.panel");
    host.run(&["settle"]);
    click_in(&mut host, "#desktop.apps.bars", &second);
    host.gone("#desktop.apps.panel");
    host.run(&["settle"]);
    assert_eq!(apps_bars(&mut host), 2);
    host.close();
}
