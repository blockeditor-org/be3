use super::*;

/// A block that lies in itself is not shown again inside its preview, and no picture of it there is
/// waited for: a render that did would end with none, and be tried again each time.
#[test]
fn a_text_that_lies_in_a_canvas_in_it_has_a_picture() {
    let mut host = HostTest::start(Options {
        // A thumbnail is a texture.
        gpu: true,
        ..Options::default()
    });
    add_a_canvas_to_a_text(&mut host);
    host.synced();
    host.click("Button \"Close tab\"");
    host.gone("#text.surface");
    // Opened again, its row can be unfolded.
    host.click("#file-tree.files > TreeItem \"above\"");
    host.key("ArrowRight");
    host.wait("TreeItem \"Canvas\"");
    host.double_click("#file-tree.files > TreeItem \"Canvas\"");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    carry_over_canvas(&mut host, "TreeItem \"above\"", 0.5);
    host.run(&["up"]);
    glide(&mut host);
    host.gone("#root.carried");
    host.run(&["settle"]);
    assert_eq!(cards(&mut host).len(), 1);
    host.synced();
    for tab in [4, 3] {
        host.click(&format!("#dock.tab.{tab}.close"));
        host.run(&["settle"]);
    }
    host.click("#file-tree.files > TreeItem \"My files\"");
    // What says that it wasn't moved lies over the bar's menu.
    host.click("Button \"Dismiss\"");
    files_arranged(&mut host, "display.large-icons");
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("a_text_that_lies_in_a_canvas_in_it_has_a_picture");
    let running = host.run(&["running"]);
    let mut editors = running.lines();
    assert!(
        !editors.any(|line| line.contains("infinite-canvas") || line.contains("text")),
        "none goes on drawing it: {running}"
    );
    host.close();
}
