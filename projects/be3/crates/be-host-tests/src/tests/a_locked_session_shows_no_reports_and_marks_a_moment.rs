use super::*;

/// Whoever finds the screen locked reads, saves and deletes none, and can still say when something
/// went wrong.
#[test]
fn a_locked_session_shows_no_reports_and_marks_a_moment() {
    let mut host = HostTest::root(
        be_wasm_root_testing::ENTRY,
        Options {
            reports: true,
            ..Options::default()
        },
    );
    host.start_screen_lock();
    host.click("#reports.open");
    host.wait("#reports.back");
    host.lock();
    host.gone("#reports.back");
    host.click("#reports.open");
    host.run(&["settle"]);
    host.gone("#reports.back");
    host.click("#reports.mark");
    host.wait("Reports (1)");
    host.close();
}
