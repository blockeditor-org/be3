use super::*;

/// The page runs on beneath the dock's bar, not beneath the strip.
#[test]
fn on_a_phone_the_strip_is_above_the_floating_bar() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.restart_on_a_phone("Pane \"Text\"");
    host.run(&["settle"]);
    host.snapshot("on_a_phone_the_strip_is_above_the_floating_bar");
    host.close();
}
