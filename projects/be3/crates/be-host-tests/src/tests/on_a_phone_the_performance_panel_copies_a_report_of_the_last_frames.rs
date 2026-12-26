use super::*;

#[test]
fn on_a_phone_the_performance_panel_copies_a_report_of_the_last_frames() {
    // The host's menu opens the Performance panel, whose button copies how the host's last frames
    // went for a person to send, and a toast says so.
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x800"]);
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.wait_still("#sheet.handle");
    host.click("#host.menu.panel.Performance");
    host.gone("#host.menu.status");
    host.wait("#performance.copy-report");
    host.run(&["settle"]);
    // The rows under the button change from run to run, and the memory graph's line lies along its
    // top edge, just below the button, as the peak nears it: only what is above both is painted.
    let (_, y, _, height) = host.place("#performance.copy-report");
    let above = format!("0,0,390,{:.0}", y + height + 1.0);
    host.crop(&above);
    host.snapshot("be_root_offers_a_performance_report_on_a_phone");
    host.click("#performance.copy-report");
    host.wait("Performance report copied");
    // The first of the root's own toasts (be-root's `OWN_TOASTS`), once it has slid in.
    host.wait_still("#toast.9223372036854775808");
    host.crop(&above);
    host.snapshot("be_root_says_a_performance_report_was_copied_on_a_phone");
    let copied = host.run(&["clipboard"]);
    assert!(
        copied.starts_with("be-host performance report\nbuild tree "),
        "{copied}"
    );
    let printed = host.run(&["performance"]);
    assert_eq!(
        copied.lines().next(),
        printed.lines().next(),
        "drive prints the same"
    );
    host.close();
}
