use super::*;

/// A moment is marked, and its report opened, while an app never answers.
#[test]
fn a_mark_waits_for_no_app_held_in_a_step() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Triangle");
    host.hang("be3.triangle", "be3:app/host#frame_needed");
    host.run(&["--no-settle", "tap", "#reports.mark"]);
    host.wait("Reports (1)");
    host.run(&["--no-settle", "key", "ctrl+shift+f12"]);
    host.wait("Reports (2)");
    host.run(&["--no-settle", "tap", "#reports.open"]);
    host.wait("#reports.save");
    host.run(&["--no-settle", "tap", "#reports.back"]);
    host.wait("#reports.mark");
    // The stopped clock would wait for the app.
    host.run(&["--no-settle", "clock", "run"]);
    host.stops_after(&["--no-settle", "close"]);
}
