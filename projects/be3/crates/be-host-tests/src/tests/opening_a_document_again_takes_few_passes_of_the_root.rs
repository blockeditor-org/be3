use super::*;

/// The kinds of document opened, each with an app of its own.
const KINDS: [&str; 3] = ["Text", "Canvas", "Chat"];

/// The passes of the root an opening takes at most, and one for a frame after it that draws
/// nothing: fewer than one frame has (`ROOT_PASSES` in be-host's root.rs), so an opening that
/// takes a little longer some day still lands in one. A text and a canvas take four and a chat
/// five, or up to six in some orders of the apps' steps. projects/be3/plans/feels_fast.md (Opening anything is
/// under 100 ms again) says who waits for whom in each.
const PASSES: u32 = 7;

/// A small document opened again is whole in the frame that opens it, with its tab, its header and
/// its content, under every seed: each pass is a wait of the root, the stack and an app for one
/// another.
#[test]
fn opening_a_document_again_takes_few_passes_of_the_root() {
    let mut host = HostTest::start(Options::default());
    // As for a keystroke: what a seed holds back lands within its frame.
    host.run(&["holds", "within-frame"]);
    for kind in KINDS {
        add_to_my_files(&mut host, kind);
        host.click("Button \"Close tab\"");
    }
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    for kind in KINDS {
        // Where the row is, so that looking it up is not counted: the page lists it too.
        let (x, y, width, height) = host.place(&format!("#file-tree.files > TreeItem \"{kind}\""));
        let row = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
        // The row's hover is drawn before the press, not counted with it.
        host.run(&["move", &row]);
        let (frames, passes, _) = frames_until_settled(&mut host, |host| host.click(&row));
        assert!(
            frames <= 2 && passes <= PASSES,
            "a {kind} opened again took {frames} frames and {passes} passes of the root"
        );
        host.click("Button \"Close tab\"");
    }
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
