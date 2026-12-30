use super::*;

/// More frames than a document takes to be there under its bar, bare, once it is opened.
const FRAMES: usize = 12;

/// What the bar of the files has beside its menu.
const FILES_NEW: &str = "#dock.pin.child.file-tree.new";

/// An app that opens a document paints before it has the document's content, and says what the
/// document has (its menu, its tools) only with it. Its page is covered until then: in no frame does
/// its bar have the menu of the tab alone, which the document's own would take the place of. The
/// files' bar, still there before, has theirs.
#[test]
fn on_a_phone_a_document_has_its_menu_once_its_content_is_there() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "A line of the text."]);
    host.become_a_phone("390x844");
    host.click("#dock.back");
    host.pause(600);
    host.wait("TreeItem \"A line of the text.\"");
    // The document is open, but what is in it never comes.
    host.hang("be3.text", "be3:block-type/host#send");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "TreeItem \"A line of the text.\""]);
    for frame in 0..FRAMES {
        let tree = host.tree();
        assert!(
            !tree.contains("#dock.menu")
                || tree.contains(FILES_NEW) && !tree.contains("#dock.back"),
            "the bar has a menu in frame {frame}:\n{tree}"
        );
        host.run(&["--no-settle", "state"]);
    }
    let tree = host.tree();
    assert!(tree.contains("#dock.back"), "it is opened:\n{tree}");
    // The stopped clock would wait for the content.
    host.run(&["--no-settle", "clock", "run"]);
    host.wait("ProgressIndicator \"Opening\"");
    // What was typed is written, so closing asks nothing, though its module never seals it.
    host.stops_after(&["--no-settle", "close"]);
}
