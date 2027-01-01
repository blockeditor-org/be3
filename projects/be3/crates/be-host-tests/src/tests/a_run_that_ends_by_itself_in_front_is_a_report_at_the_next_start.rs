use super::*;

/// One ended in the background, where a phone's system ends what it likes, and one that was closed
/// are none.
#[test]
fn a_run_that_ends_by_itself_in_front_is_a_report_at_the_next_start() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.click("#file-tree.files > #file-tree.filter");
    host.type_text("a filter");
    host.recordings();
    host.end_and_start();
    host.wait("Reports (1)");
    host.click("#reports.open");
    host.wait("The app ended by itself.");
    host.click("Button \"Delete this report\"");
    host.wait("Deleted: ");
    host.click("#reports.back");
    host.gone("Reports (1)");

    host.type_leave_and_end("");
    host.wait("Tap here when something goes wrong");
    host.run(&["settle"]);
    host.gone("Reports (1)");
    host.restart();
    host.wait("Tap here when something goes wrong");
    host.run(&["settle"]);
    host.gone("Reports (1)");
    host.close();
}
