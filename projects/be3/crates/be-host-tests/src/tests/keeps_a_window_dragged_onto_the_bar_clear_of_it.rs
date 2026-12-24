use super::*;

#[test]
fn keeps_a_window_dragged_onto_the_bar_clear_of_it() {
    // Under the root, a desktop window dragged by its grip down onto the desktop's bottom bar
    // follows the pointer while held, on a rubber band once its grip is past the work area the
    // desktop's view keeps (`frame-report.work-area`). It passes under the bar, as be-host draws
    // a view's overlays over the windows it opens. Let go, it springs back until its grip is clear of the bar, as
    // be-host's desktop springs one.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.run(&["settle"]);
    host.click("#desktop.apps");
    host.run(&["settle"]);
    host.click("#desktop.apps.sessions.new");
    host.run(&["settle"]);
    let grips: Vec<String> = host
        .tree()
        .split_whitespace()
        .filter(|word| word.starts_with("#dock.window.grip."))
        .map(str::to_owned)
        .collect();
    let grip = grips
        .last()
        .cloned()
        .expect("the new session opens in a window with a grip");
    let band = host.place("#dock.bar.band.bottom");
    let from = host.place(&grip);
    let (x, y) = (from.0 + from.2 / 2.0, from.1 + from.3 / 2.0);
    let to = band.1 + band.3 / 2.0;
    let chip = host.place("#desktop.windows.block.2");
    let (chip_x, chip_y) = (chip.0 + chip.2 / 2.0, chip.1 + chip.3 / 2.0);
    let bar = innermost(&mut host, chip_x, chip_y);
    let window = innermost(&mut host, x, y);
    host.run(&["down", &grip]);
    for step in 1..=4 {
        let step = step as f32 / 4.0;
        host.run(&["move", &format!("{x},{}", y + (to - y) * step)]);
    }
    host.run(&["settle"]);
    let held = host.place(&grip);
    assert!(
        held.1 + held.3 > band.1,
        "held, the window follows the pointer onto the bar: its grip at {held:?}, the bar at {band:?}"
    );
    let over_chip = innermost(&mut host, chip_x, chip_y);
    assert!(
        held.0 < chip.0,
        "held, the window reaches over the bar's chip: its grip at {held:?}, the chip at {chip:?}"
    );
    // The mouse holds its press for the window it drags, so another press goes to the window
    // wherever it lands, as the root routes it, even on the bar's chip that shows over it.
    assert_eq!(
        surface(&over_chip),
        surface(&window),
        "a press while the window is held reaches the window, not the bar ({bar})"
    );
    // It passes under the bar: the bar shows over it.
    host.snapshot("a_window_held_over_the_desktops_bar_passes_under_it");
    host.run(&["up"]);
    host.run(&["settle"]);
    // Let go past where its grip can be reached, it springs back on the stopped clock: the
    // window's spring (`Pull`, critically damped) lands within a quarter point in well under a
    // second.
    host.pause(1000);
    let kept = host.place(&grip);
    assert!(
        kept.1 + kept.3 <= band.1 + 0.5,
        "released, its grip is kept clear of the bar: at {kept:?}, the bar at {band:?}"
    );
    host.snapshot("be_root_keeps_a_window_dragged_onto_the_bar_clear_of_it");
    host.close();
}

fn innermost(host: &mut HostTest, x: f32, y: f32) -> String {
    let hit = host.run(&["hit", &format!("{x},{y}")]);
    hit.lines()
        .find(|line| line.starts_with("layer at"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// The surface a `hit` line names: what follows its place and size.
fn surface(line: &str) -> &str {
    let at = line
        .find("Screen")
        .unwrap_or_else(|| panic!("a press lands on a surface: {line:?}"));
    &line[at..]
}
