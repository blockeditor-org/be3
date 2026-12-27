use super::*;

#[test]
fn a_host_whose_frame_panics_ended_by_itself_at_the_next_start() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    host.panic_and_start();
    host.wait("Reports (1)");
    host.click("#reports.open");
    host.wait("The app ended by itself.");
    host.close();
}
