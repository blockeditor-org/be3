use super::*;

const DISCARD: &str = "AlertDialog \"Discard unsaved changes?\"";

#[test]
fn closing_the_window_with_a_change_unsaved_asks_and_discard_exits() {
    // Closing the window (drive's `close`, as its close button) while a change typed just
    // before is not saved yet, its storage held as a slow disk would: the root asks first,
    // having handed the stack's instance what the text sent before it counted, and Discard and
    // close exits be-host.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "Notes"]);
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "wait", DISCARD]);
    host.run(&["--no-settle", "click", "Button \"Discard and close\""]);
    // The disk catches up meanwhile, and the host, closing, stops once it saved.
    host.stops_after(&["store", "now"]);
}
