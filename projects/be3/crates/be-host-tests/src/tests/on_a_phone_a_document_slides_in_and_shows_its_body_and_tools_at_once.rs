use super::*;

/// Frames run at the moment of the tap, in which the app draws the document.
const OPENING: usize = 4;
/// More frames than the slide takes.
const SLIDING: usize = 13;
/// A tool of the text's own bar and one it puts on the page's.
const TOOLS: [&str; 2] = ["Button \"Bold\"", "Button \"Undo\""];

/// A document tapped in the files slides in over them from the next frame on, while its app still
/// draws it (`present late` holds each of its pictures back a frame). Until its picture is there
/// the page shows its name alone; then its text and its tools come together, wherever the slide is.
#[test]
fn on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "A line of the text."]);
    host.run(&["resize", "390x844"]);
    host.click("#dock.back");
    host.pause(600);
    host.wait("TreeItem \"A line of the text.\"");
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "TreeItem \"A line of the text.\""]);

    let mut bare = 0;
    let mut lefts = Vec::new();
    for frame in 0..OPENING + SLIDING {
        host.record_frame();
        let tree = host.tree();
        let shown = TOOLS.map(|tool| tree.contains(tool));
        assert_eq!(
            shown[0], shown[1],
            "a frame shows part of the tools:\n{tree}"
        );
        bare += usize::from(!shown[0]);
        let back = tree.lines().find(|line| line.contains("#dock.back at "));
        let left = back.and_then(|back| back.split(" at ").nth(1)?.split(',').next());
        lefts.push(left.map(|left| left.parse::<f32>().expect("a place")));
        match frame < OPENING {
            true => host.run(&["state"]),
            false => host.run(&["--no-settle", "pause", "16"]),
        };
    }
    assert!(bare > 0, "the page slides before its app has drawn it");
    let slid = &lefts[OPENING..];
    assert!(slid[1] > slid[4] && slid[4] > slid[7], "{lefts:?}");
    assert_eq!(lefts.last(), Some(&Some(4.0)), "{lefts:?}");
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.snapshot("on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once");
    host.close();
}
