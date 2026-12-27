use super::*;

/// Where be-reports goes with the list, so what it was yet to say would never be heard.
#[test]
fn a_report_deleted_in_a_host_that_records_no_more_is_gone() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.click("#reports.mark");
    host.key("ctrl+shift+f12");
    host.wait("Reports (2)");
    opens_the_performance_panel(&mut host);
    host.click("#performance.record");
    host.gone("#reports.mark");
    host.click("#performance.reports");
    host.click("Button \"Delete this report\"");
    host.wait("Button \"Save 1 report\"");
    host.click("Button \"Undo\"");
    host.wait("Button \"Save 2 reports\"");
    host.click("Button \"Delete this report\"");
    host.wait("Button \"Save 1 report\"");
    host.click("#reports.back");
    host.gone("#reports.back");
    host.recordings();
    let reports = std::fs::read_dir(host.data_dir().join("reports")).expect("there are reports");
    let names = reports.map(|entry| entry.expect("it is read").file_name());
    let ids = names.filter(|name| name.to_string_lossy().parse::<u64>().is_ok());
    assert_eq!(ids.count(), 1);
    host.close();
}
