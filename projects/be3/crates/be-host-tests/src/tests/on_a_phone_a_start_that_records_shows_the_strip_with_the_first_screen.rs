use super::*;

/// The strip comes with the first screen, neither before it nor after.
#[test]
fn on_a_phone_a_start_that_records_shows_the_strip_with_the_first_screen() {
    let mut host = HostTest::start(Options {
        gpu: true,
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.restart_on_a_phone("Pane \"Text\"");
    host.start_recorded_on_a_phone(None);
    host.wait("Pane \"Text\"");
    host.run(&["settle"]);
    assert_eq!(host.start_seen(), 1, "the screens the start shows");
    host.run(&["present", "now"]);
    host.close();
}
