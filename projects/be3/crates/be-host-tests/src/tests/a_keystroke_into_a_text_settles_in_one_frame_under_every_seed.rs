use super::*;

/// The frames the program ran, and the passes of the root in them, for one keystroke into a text whose first line is its title, until
/// it settled, with the clock stopped and `step on`, so each frame runs only once what the last
/// asked of the apps and the block store is done. Under `step on`, drive runs one frame of its
/// own for `frames`, which is not the keystroke's.
fn frames_for_a_key(host: &mut HostTest, key: &str) -> (u32, u32) {
    const DRIVES_OWN: u32 = 1;
    host.run(&["frames"]);
    host.type_text(key);
    let frames = host.run(&["frames"]);
    let counted = |name: &str| -> u32 {
        frames
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .and_then(|rest| rest.split(' ').next())
            .and_then(|count| count.parse().ok())
            .unwrap_or_else(|| panic!("drive counts {name}:\n{frames}"))
    };
    (
        counted("window").saturating_sub(DRIVES_OWN),
        counted("root passes").saturating_sub(DRIVES_OWN),
    )
}

/// The times one key's frame passes the root: the text draws the key and sends its edit; the edit
/// reaches the block's store, whose new name goes to those that watch the block; the files and the
/// session draw it, and the session keeps its tab's; that edit reaches the session's store; and
/// the frame the text asked for meanwhile.
const PASSES: u32 = 5;

/// Each key renames the block, which the files and the tab show, in the frame that hears it, every
/// run and under every seed: in process, what an app answers lands in the rounds of the frame
/// it answers in, which steps the root again while anything is left for it. Under a seed without
/// its holds within the frame, a held answer lands a frame late, and some key takes more.
#[test]
fn a_keystroke_into_a_text_settles_in_one_frame_under_every_seed() {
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
    let counts: Vec<(u32, u32)> = ["!", "?", "!"]
        .into_iter()
        .map(|key| frames_for_a_key(&mut host, key))
        .collect();
    assert_eq!(
        counts,
        [(1, PASSES); 3],
        "frames for each keystroke until settled, and the root's passes in them"
    );
    host.wait("Notes!?!");
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
