use super::*;

/// The times one key's frame passes the root: the text draws the key and sends its edit, which
/// reaches the block's store, whose new name goes to those that watch the block; and the files and
/// the session draw it. Where the text's caret and the session's tabs stand is sent once they are
/// still.
const PASSES: u32 = 2;

/// Each key renames the block, which the files and the tab show, in the frame that hears it, every
/// run and under every seed: in process, what an app answers lands in the rounds of the frame
/// it answers in, which steps the root again while anything is left for it. Under a seed without
/// its holds within the frame, a held answer lands a frame late, and some key takes more.
#[test]
fn a_keystroke_into_a_text_shows_in_its_own_frame_under_every_seed() {
    let mut host = HostTest::start(Options::default());
    // Under a seed (`stress --seeds`), what its rounds hold back lands within the frame that
    // held it, so the count holds under every seed (projects/be3/guides/test_host.md, Seeds).
    host.run(&["holds", "within-frame"]);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    // Each key renames the block, which the files and the tab show. An answer the host gives an
    // app is stepped through the root in the frame the app asked (`RootShell::frame`), not a
    // frame later.
    let counts: Vec<(u32, u32, u32)> = ["!", "?", "!"]
        .into_iter()
        .map(|key| frames_until_settled(&mut host, |host| host.type_text(key)))
        .collect();
    assert_eq!(
        counts,
        // The first has the store begin to time how long it stays unsaved, a step of its own that
        // the frame waits for while the clock is stopped, and that outlasts the apps' drawing.
        [(1, PASSES + 2, 0), (1, PASSES, 0), (1, PASSES, 0)],
        "frames for each keystroke until settled, the root's passes in them, and how late it shows"
    );
    host.wait("Notes!?!");
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
