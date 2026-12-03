use super::*;

/// The frames the program ran for one keystroke into a text whose first line is its title, until
/// it settled, with the clock stopped and `step on`, so each frame runs only once what the last
/// asked of the apps and the block store is done. Under `step on`, drive runs one frame of its
/// own for `frames` and one to see the program settled, which are not the keystroke's.
fn frames_for_a_key(host: &mut HostTest, key: &str) -> u32 {
    const DRIVES_OWN: u32 = 2;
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

/// Known flake, not fixed: under `stress` at 4 at a time on 4 cores, 2 to 10 runs in 100 count
/// 6 or 7 frames for one key ([4, 4, 6], [4, 7, 3]; each key takes 3 to 7), with the device
/// offline as often as online, so not the server's answers. Drive's busy reasons each frame,
/// with the block store's commands and pass ends, show the late part is a second wave: the
/// text editor's next message to its replica (`from editor`), the title's rename (a page
/// `edit`), then workspace-ui and file-tree drawing again, landing a frame or two later in slow
/// runs while every gate reports settled, so one hop of editor message, type-module rename and
/// workspace-ui redraw is not waited on. Ruled out, each still 10 in 200: `finish_commands`
/// also waiting for the end of the worker's pass that ran the commands, and a stopped clock's
/// root re-passes not bounded by the frame's deadline (`another_root_pass`). The other failure
/// verify saw ("in step with the server" timing out with 3 unsealed edits owing a seal) did
/// not show in 700 stressed runs.
#[test]
fn a_keystroke_into_a_text_settles_in_five_frames_or_fewer() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    // Each key renames the block, which the files and the tab show. An answer the host gives an
    // app is stepped through the root in the frame the app asked (`RootShell::frame`), not a
    // frame later: 6 or 7 frames a key before, 3 to 5 with it.
    let counts: Vec<u32> = ["!", "?", "!"]
        .into_iter()
        .map(|key| frames_for_a_key(&mut host, key))
        .collect();
    assert!(
        counts.iter().all(|frames| *frames <= 5),
        "frames for each keystroke until settled: {counts:?}"
    );
    host.wait("Notes!?!");
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
