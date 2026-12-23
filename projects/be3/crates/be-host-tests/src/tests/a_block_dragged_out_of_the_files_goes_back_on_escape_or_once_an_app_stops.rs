use super::*;

/// A block dragged out of the files over a canvas is let go of, and lands nowhere, once Escape is
/// pressed, it is let go of outside the window, the canvas's app stops or the files' does: nothing stays held under the pointer.
#[test]
fn a_block_dragged_out_of_the_files_goes_back_on_escape_or_once_an_app_stops() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let row = "TreeItem \"Checklist\"";

    carry_over_canvas(&mut host, row, 0.5);
    host.key("Escape");
    glide(&mut host);
    assert_eq!(host.count("#infinite-canvas.arriving"), 0);
    host.run(&["up"]);
    host.run(&["settle"]);
    assert_eq!(
        host.count("#checklist.add"),
        0,
        "and the release drops nothing"
    );

    carry_over_canvas(&mut host, row, 0.5);
    host.run(&["move", "-30,300"]);
    host.run(&["up"]);
    glide(&mut host);
    assert_eq!(host.count("#infinite-canvas.arriving"), 0);
    assert_eq!(
        host.count("#checklist.add"),
        0,
        "nor does one outside the window"
    );

    // Running Apps goes beside the canvas, below the row: a finger stops the apps there while the
    // mouse holds what it drags.
    host.run(&["drag", "#dock.splitter.workspace", "760,400"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.infinite-canvas");
    host.run(&["drag", "#dock.window.grip.panel.Apps", "164,260"]);
    host.run(&["settle"]);
    carry_over_canvas(&mut host, row, 0.5);
    host.run(&["tap", "#debug.apps.crash.be3.infinite-canvas"]);
    host.wait("stopped: It was crashed");
    host.run(&["up"]);
    glide(&mut host);

    // Another drag starts as the first did; its source stops this time.
    let at = host.place(row);
    let start = (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0);
    host.run(&["down", &format!("{},{}", start.0, start.1)]);
    host.run(&["move", &format!("{},{}", start.0 + 500.0, start.1)]);
    host.wait("#root.carried");
    host.run(&["tap", "#debug.apps.crash.be3.file-tree"]);
    glide(&mut host);
    host.run(&["up"]);
    host.close();
}
