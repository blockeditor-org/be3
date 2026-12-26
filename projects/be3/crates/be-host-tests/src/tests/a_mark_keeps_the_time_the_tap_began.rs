use super::*;

/// However late a tap is answered, it marks the moment the finger touched.
#[test]
fn a_mark_keeps_the_time_the_tap_began() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.run(&["touch", "down", "0=#reports.mark"]);
    host.run(&["--no-settle", "pause", "120000"]);
    host.run(&["touch", "up"]);
    host.wait("Marked 09:41");
    host.key("ctrl+shift+f12");
    host.wait("Marked 09:43");
    host.close();
}
