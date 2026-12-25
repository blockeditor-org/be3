use super::*;

/// Laid out by the workspace's app in the middle of what the window leaves its editors.
const MIDDLE: &str = "Heading \"No file open\"";

#[test]
fn resizing_the_window_draws_the_workspace_at_the_new_size_in_the_same_frame() {
    let mut host = HostTest::start(Options::default());
    host.wait("#file-tree.unfiled.row");
    host.run(&["move", "#file-tree.unfiled.row"]);
    host.run(&["settle"]);
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);

    let mut before = host.place(MIDDLE);
    for size in ["1000x640", "1180x760"] {
        host.run(&["--no-settle", "resize", size]);
        // The frame that takes the size.
        host.run(&["state"]);
        let first = host.place(MIDDLE);
        assert_ne!(first, before, "the window's size moves it");
        host.run(&["settle"]);
        before = host.place(MIDDLE);
        assert_eq!(
            first, before,
            "the workspace is laid out at {size} in the frame the window takes it"
        );
    }
    host.close();
}
