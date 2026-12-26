use super::*;

/// The count drive's `frames` gives for `name` (`window`, or a program's own line).
pub(super) fn counted(frames: &str, name: &str) -> u64 {
    frames
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{name}: ")))
        .and_then(|rest| rest.split(' ').next())
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("drive counts {name}'s frames:\n{frames}"))
}

#[test]
fn an_idle_text_steps_the_root_once_a_frame() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["clock", "stop"]);
    host.run(&["settle"]);
    // Where the editors stand is sent once it is still, which the stack answers in rounds.
    host.pause(2_000);
    host.run(&["frames"]);
    // Its caret blinks: frames that serve the root nothing, which each step it once. A root's
    // frame that its apps answered before its deadline leaves the deadline it dropped to be
    // completed, which is not something the host served it.
    host.run(&["pause", "2000"]);
    let frames = host.run(&["frames"]);
    let (window, passes) = (counted(&frames, "window"), counted(&frames, "root passes"));
    assert!(window > 0, "the caret's blinks ran frames:\n{frames}");
    assert_eq!(
        passes, window,
        "each frame stepped the root once:\n{frames}"
    );
    host.run(&["clock", "run"]);
    host.close();
}
