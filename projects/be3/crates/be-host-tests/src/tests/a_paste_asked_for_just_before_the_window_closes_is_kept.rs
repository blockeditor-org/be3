use super::*;

/// The clipboard's read lands only after the close was asked for (drive's `pastes hold`), as a
/// slow one may.
#[test]
fn a_paste_asked_for_just_before_the_window_closes_is_kept() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["clipboard", "Kept"]);
    host.run(&["pastes", "hold"]);
    host.run(&["--no-settle", "key", "ctrl+v"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "pastes", "now"]);
    host.start_again();
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
