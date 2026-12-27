use super::*;

/// Opens a canvas and a text beside it, then holds the text's tab over the canvas, an editor the
/// workspace places. At its right edge the canvas ends where its pane would, and the text's opens
/// beside it; in the middle the text's opens over the canvas, and is drawn over it, as anything a
/// placer draws after its children is (projects/be3/guides/apps/children.md, Drawing order).
#[test]
fn a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.run(&["drag", "Tab \"Text\"", "1090,400"]);
    host.run(&["settle"]);
    // The panes glide into the layout the drop made on the stopped clock: the settle
    // spring (stiffness 500, damping ratio 0.75) swings a 600-point move past its place once and
    // lands within a quarter point in about half a second, so a second is twice that.
    host.pause(1000);
    let canvas = host.place("Pane \"Canvas\"");
    let over = |part: f32| {
        format!(
            "{:.0},{:.0}",
            canvas.0 + canvas.2 * part,
            canvas.1 + canvas.3 * 0.5
        )
    };
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", &over(0.8)]);
    host.run(&["settle"]);
    host.pause(1000);
    let opening = host.place("#dock.drop");
    assert!(
        opening.0 >= canvas.0 + canvas.2,
        "the opening {opening:?} lies beside the canvas {canvas:?}"
    );
    host.snapshot("a_tab_dragged_to_an_open_editors_edge_opens_beside_it");
    host.run(&["move", &over(0.5)]);
    host.run(&["settle"]);
    host.pause(1000);
    let opening = host.place("#dock.drop");
    assert!(
        opening.0 < canvas.0 + canvas.2 && opening.0 + opening.2 > canvas.0,
        "the opening {opening:?} lies over the canvas {canvas:?}"
    );
    // The tree lists each layer the root draws in z-order (projects/be3/guides/running/drive.md), so the
    // opening comes after every editor the workspace places under it.
    let tree = host.run(&["tree"]);
    let line = |needle: &str| {
        tree.lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("the tree shows {needle}:\n{tree}"))
    };
    for editor in ["Pane \"Canvas\"", "Pane \"Files\""] {
        assert!(
            line(editor) < line("#dock.drop"),
            "the opening is drawn over {editor}:\n{tree}"
        );
    }
    host.snapshot("a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it");
    host.run(&["key", "Escape"]);
    host.run(&["up"]);
    host.close();
}
