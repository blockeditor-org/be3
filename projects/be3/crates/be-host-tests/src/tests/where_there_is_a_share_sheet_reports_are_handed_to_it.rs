use super::*;

#[test]
fn where_there_is_a_share_sheet_reports_are_handed_to_it() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.restart_with_share_sheet();
    host.click("#reports.mark");
    host.wait("Reports (1)");
    host.click("#reports.open");
    host.wait("Button \"Share 1 report\"");
    host.click("#reports.save");
    host.wait("Once they are sent");
    host.snapshot("reports_handed_to_a_share_sheet_can_be_deleted");
    host.click("#reports.saved.delete");
    host.wait("Deleted: ");
    host.click("Button \"Undo\"");
    host.wait("Button \"Share 1 report\"");
    host.click("#reports.back");
    host.wait("Reports (1)");
    host.close();
}
