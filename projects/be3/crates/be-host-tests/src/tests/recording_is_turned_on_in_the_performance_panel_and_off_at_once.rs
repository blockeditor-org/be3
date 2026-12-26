use super::*;

fn opens_the_panel(host: &mut HostTest) {
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.click("#host.menu.panel.Performance");
    host.wait("#performance.record");
}

/// Turned off, the strip goes at once, and the reports stay; turned on again, it comes with the
/// next start.
#[test]
fn recording_is_turned_on_in_the_performance_panel_and_off_at_once() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.run(&["tap", "#reports.mark"]);
    host.wait("Reports (1)");
    opens_the_panel(&mut host);
    host.click("#performance.record");
    host.gone("#reports.mark");
    host.click("#performance.reports");
    host.wait("#reports.save");
    host.click("#reports.back");
    host.wait("#performance.record");
    host.click("#performance.record");
    host.wait("#performance.quit");
    host.restart();
    host.wait("Reports (1)");
    host.close();
}
