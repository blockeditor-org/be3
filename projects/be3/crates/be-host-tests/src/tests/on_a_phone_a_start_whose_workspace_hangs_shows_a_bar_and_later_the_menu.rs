use super::*;

/// A start whose main view never draws shows nothing for a second, then the root's bar alone, and
/// after five the menu beside it, to go elsewhere from.
#[test]
fn on_a_phone_a_start_whose_workspace_hangs_shows_a_bar_and_later_the_menu() {
    let mut host = HostTest::start(Options::default());
    host.start_recorded_on_a_phone(Some(("be3.workspace-ui", "be3:app/host#laid_out")));
    // The stopped clock would wait for it.
    host.run(&["--no-settle", "clock", "run"]);
    let shows = |host: &mut HostTest, after: &str| {
        host.run(&["--no-settle", "pause", after]);
        let screen = host.run(&["--no-settle", "tree"]);
        (
            screen.contains("Loading the app"),
            screen.contains("Button"),
        )
    };
    assert_eq!(shows(&mut host, "500"), (false, false), "at first");
    assert_eq!(shows(&mut host, "600"), (true, false), "after a second");
    assert_eq!(shows(&mut host, "3000"), (true, false), "after four");
    assert_eq!(shows(&mut host, "1000"), (true, true), "after five");
    host.run(&["--no-settle", "close"]);
    host.wait("Button \"Close anyway\"");
    host.stops_after(&["--no-settle", "click", "Button \"Close anyway\""]);
}
