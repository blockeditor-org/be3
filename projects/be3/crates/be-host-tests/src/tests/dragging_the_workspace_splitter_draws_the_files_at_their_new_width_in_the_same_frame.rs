use super::*;

const SPLITTER: &str = "#dock.splitter.workspace";
/// Laid out by the files' app at the width it is given.
const ROW: &str = "#file-tree.unfiled.row";

fn at(x: f32, y: f32) -> String {
    format!("{x:.0},{y:.0}")
}

#[test]
fn dragging_the_workspace_splitter_draws_the_files_at_their_new_width_in_the_same_frame() {
    let mut host = HostTest::start(Options::default());
    host.wait(SPLITTER);
    host.wait(ROW);
    host.run(&["settle"]);
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);

    let (x, y, width, height) = host.place(SPLITTER);
    let middle = (x + width / 2.0, y + height / 2.0);
    host.run(&["down", &at(middle.0, middle.1)]);
    let mut row = host.place(ROW);
    for step in 1..=3 {
        host.run(&[
            "--no-settle",
            "move",
            &at(middle.0 + 24.0 * step as f32, middle.1),
        ]);
        let first = host.place(ROW);
        assert!(first.2 > row.2, "the splitter widens the files");
        host.run(&["--no-settle", "frames"]);
        host.run(&["settle"]);
        let after = host.run(&["--no-settle", "frames"]).to_string();
        for app in ["be3.file-tree", "be3.workspace-ui"] {
            assert!(
                !after.contains(app),
                "each app drew its new size once, and none steps again: {after}"
            );
        }
        row = host.place(ROW);
        assert_eq!(
            first, row,
            "the files are laid out at the width the splitter gives them in the frame that moves it, step {step}"
        );
    }
    host.run(&["up"]);
    host.run(&["settle"]);
    let moved = host.place(SPLITTER);
    assert!(
        moved.0 > x + 48.0,
        "the drag moves the splitter, from {x} to {}",
        moved.0
    );
    host.close();
}
