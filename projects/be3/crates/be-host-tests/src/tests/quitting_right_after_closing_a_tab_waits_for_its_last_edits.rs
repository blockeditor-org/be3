use super::*;

#[test]
fn quitting_right_after_closing_a_tab_waits_for_its_last_edits() {
    // be-host exits only once the app answered the close, whose last edits it then saved, and
    // asks nothing.
    let host = quitting();
    host.stops_after(&["--no-settle", "hold", "off"]);
}
