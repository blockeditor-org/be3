use super::*;

/// Where the text and the files are across the phone: the text's left edge, and the files'.
fn across(host: &mut HostTest) -> (f32, f32) {
    let files = host.place("#file-tree.filter").0;
    (host.place("Pane \"Text\"").0, files)
}

/// The files, opened to a folder, go back too, to the files above. A text swiped back shows them
/// beneath it, and still has the gesture to its end: it follows the finger, comes back once the
/// gesture is cancelled, or the app left in the middle of it, is caught by another begun on its way,
/// and goes at the next, its tab with it. What is open over the files closes on back before them.
#[test]
fn on_a_phone_a_back_gesture_moves_the_text_over_a_folder_that_goes_back_too() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    host.run(&["tap", "TreeItem \"My files\""]);
    host.wait("#file-tree.back");
    host.click(NEW);
    host.wait("MenuItem \"Text\"");
    host.pause(600);
    host.run(&["tap", "MenuItem \"Text\""]);
    host.pause(600);
    host.wait("Pane \"Text\"");

    host.run(&["back", "left"]);
    let mut left = 0.0;
    for progress in ["0.2", "0.4", "0.6", "0.8", "1"] {
        host.run(&["back", progress]);
        host.pause(16);
        let (text, _) = across(&mut host);
        assert!(
            text > left + 10.0,
            "the text follows the finger at {progress}: {left} then {text}"
        );
        left = text;
    }
    host.run(&["back", "cancel"]);
    host.pause(1000);
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "the text is back whole");
    host.gone("#file-tree.filter");

    // The next gesture takes hold of the text as it returns, not of the files it still uncovers.
    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    host.run(&["back", "cancel"]);
    host.pause(16);
    let returning = across(&mut host).0;
    assert!(returning > 10.0, "the text is on its way back: {returning}");
    host.run(&["back", "left"]);
    host.run(&["back", "1"]);
    host.pause(16);
    let held = across(&mut host).0;
    assert!(held >= returning, "held again: {returning} then {held}");
    host.run(&["back", "cancel"]);
    host.pause(1000);
    assert_eq!(host.place("Pane \"Text\"").0, 0.0, "the text is back again");

    host.run(&["back", "left"]);
    host.run(&["back", "0.6"]);
    host.pause(16);
    assert!(across(&mut host).0 > 10.0, "held part of the way");
    host.run(&["background"]);
    host.run(&["foreground"]);
    host.pause(1000);
    let left = host.place("Pane \"Text\"").0;
    assert_eq!(left, 0.0, "leaving the app cancels the gesture");

    host.run(&["back"]);
    host.pause(1000);
    host.gone("Pane \"Text\"");
    assert_eq!(host.place("Pane \"Files\"").0, 0.0, "the files are whole");
    host.wait("#file-tree.back");
    nothing_open(&mut host);
    // The list over the files had that back, not the folder beneath it.
    host.wait("#file-tree.back");

    host.run(&["back"]);
    host.pause(1000);
    host.gone("#file-tree.back");
    host.run(&["tap", "TreeItem \"My files\""]);
    host.wait("#file-tree.back");
    host.close();
}
