use super::*;

/// Opens a canvas and a text beside it, then holds the text's tab over the canvas's left edge:
/// the ghost of where it would land, held under the pointer, lies over the canvas, an editor the
/// workspace places, and is drawn over it, as anything a placer draws after its children is
/// (guides/apps/children.md, Drawing order).
pub(super) fn hold_a_tab_over_the_canvas(own_ui: bool, name: &str) {
    let mut host = HostTest::start(Options {
        own_ui,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.run(&["drag", "Tab \"Text\"", "1090,400"]);
    host.run(&["settle"]);
    // The panes glide into the layout the drop made on the stopped clock: the settle
    // spring (stiffness 500, damping ratio 0.75) swings a 600-point move past its place once and
    // lands within a quarter point in about half a second, so a second is twice that.
    host.pause(1000);
    let canvas = host.place("Pane \"Canvas\"");
    let over = format!(
        "{:.0},{:.0}",
        canvas.0 + canvas.2 * 0.8,
        canvas.1 + canvas.3 * 0.5
    );
    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", &over]);
    host.run(&["settle"]);
    host.pause(1000);
    let ghost = host.place("#dock.drop");
    assert!(
        ghost.0 < canvas.0 + canvas.2 && ghost.0 + ghost.2 > canvas.0,
        "the ghost {ghost:?} lies over the canvas {canvas:?}"
    );
    // Under a root the tree lists each layer it draws in z-order (guides/running/drive.md), so
    // the ghost's comes after every editor the workspace places under it; be-host's own tree
    // does not follow its paint order, which the painting shows instead.
    if !own_ui {
        let tree = host.run(&["tree"]);
        let line = |needle: &str| {
            tree.lines()
                .position(|line| line.contains(needle))
                .unwrap_or_else(|| panic!("the tree shows {needle}:\n{tree}"))
        };
        for editor in ["Pane \"Canvas\"", "Pane \"Files\""] {
            assert!(
                line(editor) < line("#dock.drop"),
                "the ghost is drawn over {editor}:\n{tree}"
            );
        }
    }
    host.snapshot(name);
    host.run(&["key", "Escape"]);
    host.run(&["up"]);
    host.close();
}

#[test]
fn a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it() {
    hold_a_tab_over_the_canvas(
        false,
        "a_tab_dragged_over_an_open_editor_shows_where_it_lands_above_it",
    );
}
