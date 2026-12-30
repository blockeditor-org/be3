use super::*;

/// While it records be-host outlives its root: the list says why the root stopped and holds a
/// report of it, until the person closes the host.
#[test]
fn a_root_that_stops_marks_itself_and_its_report_can_be_written_in() {
    let options = Options {
        reports: true,
        ..Options::default()
    };
    let mut host = HostTest::root(be_wasm_root_testing::ENTRY, options);
    host.run(&["settle"]);
    host.key("F7");
    host.wait("The app stopped");
    host.wait("#reports.save");
    host.snapshot("a_root_that_stops_marks_itself_and_its_report_can_be_written_in_listed");
    let log = host.stops_after(&["click", "#reports.close"]);
    assert!(
        log.contains("the root root_testing.wasm stopped: it described its window"),
        "be-host says why its root stopped as it exits:\n{log}"
    );
}
