use super::*;

const SAVED: &str = "Changes: Saved on this device";
const UNSAVED: &str = "Changes: Not all saved on this device yet";

/// The text, beside the panel that floats over it.
const BESIDE: &str = "1000,300";

/// A close asked for while a change is unsaved has the stack save at once and say so with each
/// letter. Who then stays open types on as before: that a letter is saved is told once it has been
/// for a moment.
#[test]
fn closing_the_window_with_a_change_unsaved_and_staying_open_tells_of_saving_as_before() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.BlockStack");
    host.wait(SAVED);
    host.run(&["click", BESIDE]);
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "Notes"]);
    host.run(&["--no-settle", "close"]);
    host.run(&["--no-settle", "pause", "1100"]);
    host.run(&["--no-settle", "wait", DISCARD]);
    host.run(&["--no-settle", "click", "Button \"Cancel\""]);
    host.run(&["store", "now"]);
    host.run(&["settle"]);
    host.wait(SAVED);

    // Hurried, the stack would tell at once whatever it was told of the window.
    host.run(&["hurry", "off"]);
    host.run(&["click", BESIDE]);
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "!"]);
    host.run(&["--no-settle", "wait", UNSAVED]);
    host.run(&["store", "now"]);
    let mut told = Vec::new();
    for _ in 0..50 {
        host.run(&["--no-settle", "pause", "100"]);
        told.push(host.run(&["--no-settle", "tree"]).contains(SAVED));
    }
    told.dedup();
    assert_eq!(
        told,
        [false, true],
        "it is told saved once, not between the two times the letter is written"
    );
    host.close();
}
