use super::*;

/// A canvas's tool bar carried by its grip over the text open beside it is drawn over the text:
/// the workspace, whose dock the canvas's joined, draws the carried bar after the editors it
/// places, and a live tab's editor lies under the workspace's pixels (guides/apps/children.md,
/// Drawing order).
pub(super) fn carry_a_tool_bar_over_the_text(own_ui: bool, name: &str) {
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
    let text = host.place("Pane \"Text\"");
    let grip = host.place("#infinite-canvas.dock.grip");
    let start = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    let to = (text.0 + text.2 * 0.3, text.1 + text.3 * 0.5);
    host.run(&["down", "#infinite-canvas.dock.grip"]);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = start.0 + (to.0 - start.0) * share;
        let y = start.1 + (to.1 - start.1) * share;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.run(&["settle"]);
    host.pause(600);
    let bar = host.place("#infinite-canvas.dock");
    assert!(
        bar.0 + bar.2 > text.0 && bar.1 > text.1 && bar.1 < text.1 + text.3,
        "the carried bar {bar:?} lies over the text {text:?}"
    );
    // Under a root the tree lists each layer it draws in z-order (guides/running/drive.md), so
    // the carried bar's comes after the text's; be-host's own tree does not follow its paint
    // order, which the painting shows instead.
    if !own_ui {
        let tree = host.run(&["tree"]);
        let line = |needle: &str| {
            tree.lines()
                .position(|line| line.contains(needle))
                .unwrap_or_else(|| panic!("the tree shows {needle}:\n{tree}"))
        };
        assert!(
            line("Pane \"Text\"") < line("#infinite-canvas.dock "),
            "the carried bar is drawn over the text:\n{tree}"
        );
    }
    host.snapshot(name);
    host.run(&["key", "Escape"]);
    host.run(&["up"]);
    host.close();
}

#[test]
fn a_tool_bar_carried_over_an_open_editor_is_drawn_above_it() {
    carry_a_tool_bar_over_the_text(
        false,
        "a_tool_bar_carried_over_an_open_editor_is_drawn_above_it",
    );
}
