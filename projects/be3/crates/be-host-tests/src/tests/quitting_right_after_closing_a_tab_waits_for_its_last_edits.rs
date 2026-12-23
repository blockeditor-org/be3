use super::*;

#[test]
fn quitting_right_after_closing_a_tab_waits_for_its_last_edits() {
    // A tab closed while its app is slow, and the window right after: be-host exits only once the
    // app answered the close, whose last edits it then saved, and asks nothing.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "Kept"]);
    host.run(&["hold", "be3.text"]);
    host.click("Button \"Close tab\"");
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "2000"]);
    let tree = host.run(&["--no-settle", "tree"]);
    assert!(!tree.contains(DISCARD), "it waits for the app");
    host.stops_after(&["--no-settle", "hold", "off"]);
}
