use super::*;

/// The question is the root's, which the list would cover.
#[test]
fn a_window_closed_over_the_reports_asks_about_what_is_not_saved() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "Notes"]);
    host.run(&["--no-settle", "click", "#reports.open"]);
    host.run(&["--no-settle", "wait", "#reports.back"]);
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "1100"]);
    host.run(&["--no-settle", "wait", DISCARD]);
    host.run(&["--no-settle", "wait", "not", "#reports.back"]);
    host.run(&["--no-settle", "click", "Button \"Discard and close\""]);
    host.stops_after(&["store", "now"]);
}
