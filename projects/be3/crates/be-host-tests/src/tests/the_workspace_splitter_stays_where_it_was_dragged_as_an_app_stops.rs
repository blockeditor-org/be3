use super::*;

const SPLITTER: &str = "#dock.splitter.workspace";

/// The layout is the root's, so an app that stops takes only its own tabs with it.
#[test]
fn the_workspace_splitter_stays_where_it_was_dragged_as_an_app_stops() {
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.run(&["drag", SPLITTER, "560,400"]);
    host.run(&["settle"]);
    let dragged = host.place(SPLITTER);
    assert!(dragged.0 > 500.0, "it was dragged, to {}", dragged.0);

    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.infinite-canvas");
    host.run(&["tap", "#debug.apps.crash.be3.infinite-canvas"]);
    host.run(&["settle"]);
    assert_eq!(host.place(SPLITTER), dragged, "the canvas's");

    host.run(&["tap", "#debug.apps.crash.be3.file-tree"]);
    host.run(&["settle"]);
    assert_eq!(host.place(SPLITTER), dragged, "the files'");
    host.close();
}
