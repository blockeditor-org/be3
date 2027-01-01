use super::*;

/// Frames run at the moment of the tap, in which the app draws the document.
const OPENING: usize = 4;
/// More frames than the slide takes.
const SLIDING: usize = 13;
/// A tool of the text's own bar and one it puts on the page's.
const TOOLS: [&str; 2] = ["Button \"Bold\"", "#dock.pin.editor.undo"];

/// Where `target` starts across the window.
fn left(tree: &str, target: &str) -> Option<f32> {
    let line = tree
        .lines()
        .find(|line| line.contains(&format!("{target} ")))?;
    line.split(" at ").nth(1)?.split(',').next()?.parse().ok()
}

/// A document tapped in the files slides in over them from the next frame on, while its app still
/// draws it (`present late` holds each of its pictures back a frame). Until its picture is there
/// the bar, which stays still, shows its name alone; then its text and its tools come together, wherever
/// the slide is. What the bar holds comes with the page, and a back gesture takes it back as far.
#[test]
fn on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "A line of the text."]);
    host.become_a_phone("390x844");
    host.click("#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    host.wait("TreeItem \"A line of the text.\"");
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "TreeItem \"A line of the text.\""]);

    let mut bare = 0;
    let mut lefts = Vec::new();
    let mut backs = Vec::new();
    for frame in 0..OPENING + SLIDING {
        host.record_frame();
        let tree = host.tree();
        let shown = TOOLS.map(|tool| tree.contains(tool));
        assert_eq!(
            shown[0], shown[1],
            "a frame shows part of the tools:\n{tree}"
        );
        bare += usize::from(!shown[0]);
        assert_eq!(left(&tree, "#dock.stack"), Some(8.0), "the bar stays still");
        backs.extend(left(&tree, "#dock.back"));
        lefts.push(left(&tree, TOOLS[0]));
        match frame < OPENING {
            true => host.run(&["state"]),
            false => host.run(&["--no-settle", "pause", "16"]),
        };
    }
    assert!(bare > 0, "the page slides before its app has drawn it");
    let slid = &lefts[OPENING..];
    assert!(slid[1] > slid[4] && slid[4] > slid[7], "{lefts:?}");
    assert_eq!(slid[SLIDING - 2], slid[SLIDING - 1], "at rest: {lefts:?}");
    assert!(backs.is_sorted(), "back comes in with the page: {backs:?}");
    assert_eq!(backs.last(), Some(&8.0), "and is then in its place");
    // Held as far as a finger takes it, and on its way once it is let go.
    host.run(&["--no-settle", "back", "left"]);
    for step in [
        &["back", "1"][..],
        &["back", "commit"],
        &["pause", "16"],
        &["pause", "16"],
    ] {
        host.run(&[&["--no-settle"], step].concat());
        host.record_frame();
        let tree = host.tree();
        assert_eq!(left(&tree, "#dock.stack"), Some(8.0), "{tree}");
        let back = left(&tree, "#dock.back");
        assert!(
            back.is_none_or(|back| back <= 8.0),
            "it goes with the page: {tree}"
        );
    }
    host.pause(600);
    host.wait("TreeItem \"A line of the text.\"");
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.snapshot("on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once");
    host.close();
}
