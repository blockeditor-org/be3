use super::*;

const DOCKED: &str = "#dock.window.grip.block.3";
const FLOATING: &str = "#dock.window.grip.block.2";
const SHELL: &str = "at 0,0 size 1100x720";

fn new_session(host: &mut HostTest, chip: &str) {
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait(chip);
    host.run(&["settle"]);
}

fn innermost(host: &mut HostTest, x: f32, y: f32) -> String {
    let hit = host.run(&["hit", &format!("{x},{y}")]);
    hit.lines()
        .find(|line| line.starts_with("layer at"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

#[test]
fn a_window_over_a_tab_docked_on_the_desktop_draws_above_it() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    new_session(&mut host, "#desktop.windows.block.2");
    new_session(&mut host, "#desktop.windows.block.3");
    let grip = host.place(DOCKED);
    let tab = format!("{},{}", grip.0 + grip.2 + 40.0, grip.1 + grip.3 / 2.0);
    host.run(&["drag", &tab, "12,360", "12"]);
    host.gone(DOCKED);
    host.run(&["settle"]);
    // The panes glide into the layout the drop made on the stopped clock: the settle
    // spring (stiffness 500, damping ratio 0.75) swings a 600-point move past its place once and
    // lands within a quarter point in about half a second, so a second is twice that.
    host.pause(1000);

    let docked = innermost(&mut host, 12.0, 600.0);
    assert!(
        !docked.is_empty() && !docked.contains(SHELL),
        "the session docked along the left edge takes presses where no window covers it: {docked}"
    );
    let floating = host.place(FLOATING);
    let y = floating.1 + 300.0;
    let mut x = floating.0 + 10.0;
    let mut dock = Vec::new();
    while x < 540.0 {
        let reached = innermost(&mut host, x, y);
        assert_ne!(
            reached, docked,
            "a press at {x},{y} on the window over the docked session reaches the window"
        );
        if reached.contains(SHELL) {
            dock.push(x);
        }
        x += 6.0;
    }
    // The dock itself takes only the press between the window's own panes, not one on the docked
    // session's splitter under the window, at 260.
    assert!(
        matches!(dock[..], [splitter] if splitter > 300.0),
        "only the window's own splitter is the dock's: {dock:?}"
    );
    host.snapshot("a_window_over_a_tab_docked_on_the_desktop_draws_above_it");
    host.close();
}
