use super::*;

/// A text's editor, with the keyboard, asks for a paste with Ctrl+V, and the read is slow
/// (drive's `pastes hold`): the keyboard moves to a dialog of the root's before it lands, so
/// what it brings reaches neither the text nor the dialog's field. With the keyboard back, the
/// next paste reaches the text.
#[test]
fn a_paste_that_lands_after_the_editor_lost_the_keyboard_reaches_no_view() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["clipboard", "secret"]);
    host.run(&["pastes", "hold"]);
    // What it reads waits, so nothing settles until it lets the read go.
    host.run(&["--no-settle", "key", "ctrl+v"]);
    host.run(&["--no-settle", "click", "#dock.files.menu"]);
    host.run(&["--no-settle", "pause", "500"]);
    let account = "#dock.files.menu.child.file-tree.host-menu";
    host.run(&["--no-settle", "click", account]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "click", "#host.menu.about"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "wait", "Dialog \"About\""]);
    host.run(&["pastes", "now"]);
    assert!(
        !host.shown("secret"),
        "a paste that lands after the text lost the keyboard reaches no view"
    );
    host.key("Escape");
    host.gone("Dialog \"About\"");
    host.click("#text.surface");
    host.run(&["clipboard", "words"]);
    host.key("ctrl+v");
    host.wait("words");
    assert!(!host.shown("secret"), "the late paste never landed");
    host.close();
}
