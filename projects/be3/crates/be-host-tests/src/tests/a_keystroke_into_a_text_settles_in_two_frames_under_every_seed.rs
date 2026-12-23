use super::*;

/// The frames the program ran for one keystroke into a text whose first line is its title, until
/// it settled, with the clock stopped and `step on`, so each frame runs only once what the last
/// asked of the apps and the block store is done. Under `step on`, drive runs one frame of its
/// own for `frames`, which is not the keystroke's.
fn frames_for_a_key(host: &mut HostTest, key: &str) -> u32 {
    const DRIVES_OWN: u32 = 1;
    host.run(&["frames"]);
    host.type_text(key);
    let frames = host.run(&["frames"]);
    let counted: u32 = frames
        .lines()
        .find_map(|line| line.strip_prefix("window: "))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("drive counts the window's frames:\n{frames}"));
    counted.saturating_sub(DRIVES_OWN)
}

/// Each key renames the block, which the files and the tab show, in the same two frames every
/// run and under every seed: in process, what an app answers lands in the rounds of the frame
/// it answers in. In the second the apps go on with what the first's last pass handed them: the
/// text draws what it heard as the edit was saved. Under a seed without its holds within the
/// frame, a held answer lands a frame late, and some key takes more.
#[test]
fn a_keystroke_into_a_text_settles_in_two_frames_under_every_seed() {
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
    let counts: Vec<u32> = ["!", "?", "!"]
        .into_iter()
        .map(|key| frames_for_a_key(&mut host, key))
        .collect();
    assert_eq!(counts, [2, 2, 2], "frames for each keystroke until settled");
    host.wait("Notes!?!");
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
