use super::*;

/// Frames recorded after the tap's own: the five of the opening, and one more that shows it has
/// settled.
const FRAMES: usize = 6;

/// On a phone, with presents late and the clock stopped, each frame of opening a document from
/// the files under the root is recorded as it is: the first shows the Files pane's bar over its
/// tree not yet drawn again (the file tree's present answering the tap held for the next frame,
/// as `present late` has it), the next ones the document's bar, and the last the document with its caret
/// in its text and its bar whole: going back closed it, so it opens anew. Under `step on` no
/// frame runs between commands, and the root takes in what its apps send unasked as its next
/// frame starts, so every run records the same frames (projects/be3/guides/running/drive.md, The clock).
#[test]
fn on_a_phone_each_frame_of_opening_a_document_is_the_same_every_run_under_step_on() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.run(&["resize", "390x844"]);
    host.click("#dock.back");
    host.pause(600);
    host.gone("Pane \"Text\"");
    host.wait("TreeItem \"Text\"");
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);

    host.run(&["--no-settle", "tap", "TreeItem \"Text\""]);
    for _ in 0..FRAMES {
        host.record_frame();
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.wait("Pane \"Text\"");
    host.snapshot("on_a_phone_opening_a_document_frame_by_frame");
    host.close();
}
