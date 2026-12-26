use super::*;

/// A root in an endless loop is interrupted, which marks it as any other failure of its does.
#[test]
fn a_root_that_never_ends_a_step_marks_itself_and_the_reports_outlive_it() {
    let options = Options {
        reports: true,
        ..Options::default()
    };
    let mut host = HostTest::root(be_wasm_root_testing::ENTRY, options);
    host.run(&["settle"]);
    host.key("F10");
    host.wait("The app stopped");
    host.wait("#reports.save");
    host.stops_after(&["click", "#reports.close"]);
}
