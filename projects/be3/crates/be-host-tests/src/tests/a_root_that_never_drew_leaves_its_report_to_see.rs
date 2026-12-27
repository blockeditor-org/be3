use super::*;

/// The window is seen though its root never had anything to show: the list says why it stopped.
#[test]
fn a_root_that_never_drew_leaves_its_report_to_see() {
    let options = Options {
        gpu: true,
        reports: true,
        ..Options::default()
    };
    let mut host = HostTest::root("absent.wasm", options);
    host.wait("The app stopped");
    host.start_recorded_on_a_phone(None);
    host.wait("The app stopped");
    host.run(&["settle"]);
    assert!(host.start_seen() > 0, "the list shows");
    host.stops_after(&["click", "#reports.close"]);
}
