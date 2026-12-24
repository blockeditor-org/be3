use super::*;

/// An edit made just before the window closes is most often still being saved as the root looks:
/// it waits for that a while before it asks about discarding it.
#[test]
fn closing_the_window_right_after_an_edit_asks_nothing_once_it_is_saved() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "Notes"]);
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "wait", "not", DISCARD]);
    host.stops_after(&["store", "now"]);
}
