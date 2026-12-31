use super::*;

/// More frames than the slide takes.
const SLIDE: usize = 16;

/// A document whose app sends nothing (`hold`) slides in all the same, bare under its name, and
/// says that it loads once it stands there; its text and its tools take that one's place together.
#[test]
fn on_a_phone_a_document_that_takes_long_slides_in_bare_and_then_says_that_it_loads() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "A line of the text."]);
    host.become_a_phone("390x844");
    host.click("#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    host.wait("TreeItem \"A line of the text.\"");
    host.run(&["step", "on"]);
    host.run(&["hold", "be3.text"]);
    host.run(&["--no-settle", "tap", "TreeItem \"A line of the text.\""]);
    let mut slid = 0;
    loop {
        host.run(&["--no-settle", "pause", "16"]);
        let tree = host.tree();
        assert!(
            !tree.contains("#text.surface"),
            "it has part of the text:\n{tree}"
        );
        if tree.contains("Opening") {
            break;
        }
        slid += 1;
        assert!(slid < SLIDE, "it says that it loads:\n{tree}");
        if slid == 4 {
            host.record_frame();
        }
    }
    assert!(slid > 4, "it says so while it slides in, frame {slid}");
    host.wait("ProgressIndicator \"Opening\"");
    host.gone("Pane \"Files\"");
    host.gone("Button \"Undo\"");
    host.record_frame();
    host.run(&["hold", "off"]);
    host.run(&["step", "off"]);
    host.wait("#text.surface");
    host.gone("ProgressIndicator \"Opening\"");
    host.wait("Button \"Undo\"");
    host.snapshot(
        "on_a_phone_a_document_that_takes_long_slides_in_bare_and_then_says_that_it_loads",
    );
    host.close();
}
