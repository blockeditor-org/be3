use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_the_desktop_shell() {
    // Under `--desktop` the root shows the desktop shell as its session's editor, its bars
    // along the display's edges.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.snapshot("be_root_shows_the_desktop_shell");
    host.close();
}
