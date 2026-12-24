use super::*;

const GRIP: &str = "#dock.window.grip.block.2";
const PANE: &str = "Pane \"Files\"";

/// The apps stepped since this was last asked: one steps for all it is sent.
fn stepped(host: &mut HostTest) -> Vec<String> {
    let frames = host.run(&["frames"]);
    let apps = frames.lines().filter_map(|line| line.split_once(": "));
    apps.map(|(app, _)| app.to_owned())
        .filter(|app| app.starts_with("be3."))
        .collect()
}

/// The root moves the window it is dragging by itself: neither the desktop's app, whose window it
/// is, nor the editors in it hear of where it is on the way.
#[test]
fn a_window_dragged_on_the_desktop_sends_the_apps_nothing_until_it_is_let_go() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait(PANE);
    host.run(&["settle"]);
    host.synced();
    let before = host.place(PANE);
    let grip = host.place(GRIP);
    let grip = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    let to = |host: &mut HostTest, by: f32| {
        host.run(&["move", &format!("{},{}", grip.0 + by, grip.1 + by)]);
    };
    to(&mut host, 0.0);
    let at = format!("{},{}", grip.0, grip.1);
    host.run(&["down", &at]);
    to(&mut host, 10.0);
    host.run(&["settle"]);

    host.run(&["frames"]);
    for by in [15.0, 20.0, 25.0, 30.0, 35.0, 40.0] {
        to(&mut host, by);
        host.run(&["settle"]);
    }
    assert_eq!(
        stepped(&mut host),
        Vec::<String>::new(),
        "nothing on the way"
    );
    let moved = host.place(PANE);
    assert_eq!((moved.0, moved.1), (before.0 + 40.0, before.1 + 40.0));

    host.run(&["up"]);
    host.run(&["settle"]);
    assert_ne!(
        stepped(&mut host),
        Vec::<String>::new(),
        "and where it went once it is let go"
    );
    host.close();
}
