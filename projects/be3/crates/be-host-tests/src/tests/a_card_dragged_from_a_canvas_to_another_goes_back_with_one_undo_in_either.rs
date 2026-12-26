use super::*;

/// A card dragged from one canvas to another beside it is one move: an undo in the canvas it left
/// takes it out of the other too, a redo there makes it again, and an undo in the canvas it went
/// to puts it back as well.
#[test]
fn a_card_dragged_from_a_canvas_to_another_goes_back_with_one_undo_in_either() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    add_to_canvas(&mut host, "Checklist");
    start_adding_to_my_files(&mut host, "Canvas");
    host.type_text("Sketch");
    host.key("Enter");
    host.wait("Tab \"Sketch\" selected");
    host.run(&["drag", "Tab \"Sketch\"", "1090,400"]);
    host.run(&["settle"]);
    let [canvas, sketch] = canvases(&mut host)[..] else {
        panic!("the canvases are side by side:\n{}", host.tree());
    };
    let home = card_in(&mut host, canvas);

    let from = (home[0] + home[2] / 3.0, home[1] + 26.0);
    host.run(&["down", &format!("{},{}", from.0, from.1)]);
    for to in [(from.0 + 30.0, from.1 + 30.0), middle(sketch)] {
        host.run(&["move", &format!("{},{}", to.0, to.1)]);
    }
    host.wait("#root.carried");
    host.run(&["up"]);
    glide(&mut host);
    let there = card_in(&mut host, sketch);

    let step = |host: &mut HostTest, on: [f32; 4], key: &str| {
        // Two presses in a row would be a double one, which writes a text.
        host.pause(1000);
        // Beside the tools, below the card.
        let empty = (on[0] + 4.0, on[1] + on[3] - 60.0);
        host.run(&["click", &format!("{},{}", empty.0, empty.1)]);
        host.key(key);
        host.run(&["settle"]);
    };
    step(&mut host, canvas, "ctrl+z");
    assert_eq!(card_in(&mut host, canvas), home, "undone where it left");
    step(&mut host, canvas, "ctrl+shift+z");
    assert_eq!(card_in(&mut host, sketch), there, "made again there");
    step(&mut host, sketch, "ctrl+z");
    assert_eq!(card_in(&mut host, canvas), home, "undone where it went");

    // Moved again, the other closed: nothing shown asks for what the undo changes.
    step(&mut host, canvas, "ctrl+shift+z");
    card_in(&mut host, sketch);
    host.click("Tab \"Sketch\"");
    let tree = host.tree();
    let closers = tree
        .lines()
        .filter(|line| line.contains("Button \"Close tab\""));
    let there = |place: &[f32; 4]| place[0] >= sketch[0];
    let closer = closers.filter_map(place_in).find(there);
    let (x, y) = middle(closer.expect("its tab closes"));
    host.run(&["click", &format!("{x},{y}")]);
    host.gone("Tab \"Sketch\"");
    let [canvas] = canvases(&mut host)[..] else {
        panic!("one canvas is left:\n{}", host.tree());
    };
    step(&mut host, canvas, "ctrl+z");
    card_in(&mut host, canvas);
    host.close();
}

/// Where the canvases on the screen are.
fn canvases(host: &mut HostTest) -> Vec<[f32; 4]> {
    let tree = host.tree();
    let panes = tree.lines().filter(|line| line.contains("Pane \"Canvas\""));
    panes.filter_map(place_in).collect()
}

/// Where the only card on the screen is, which is in `pane`.
fn card_in(host: &mut HostTest, pane: [f32; 4]) -> [f32; 4] {
    host.synced();
    let [(_, card)] = &cards(host)[..] else {
        panic!("one card:\n{}", host.tree());
    };
    let middle = middle(*card);
    assert!(
        (pane[0]..pane[0] + pane[2]).contains(&middle.0),
        "in the pane {pane:?}:\n{}",
        host.tree()
    );
    *card
}
