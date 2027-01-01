use super::*;

const HELD: &str = "#infinite-canvas.arriving";

/// Two canvases side by side: a shape dragged from one to the other leaves the first for the
/// second, and dragged back with Ctrl held stays in both. Each lands under the pointer.
#[test]
fn a_shape_dragged_onto_another_canvas_moves_there_and_with_ctrl_is_copied() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    start_adding_to_my_files(&mut host, "Canvas");
    host.type_text("Sketch");
    host.key("Enter");
    host.wait("TreeItem \"Sketch\"");
    host.wait("Tab \"Sketch\" selected");
    host.run(&["drag", "Tab \"Sketch\"", "1090,400"]);
    host.run(&["settle"]);
    host.pause(1000);
    let panes: Vec<(f32, f32)> = host
        .tree()
        .lines()
        .filter(|line| line.contains("Pane \"Canvas\""))
        .filter_map(place_in)
        .map(middle)
        .collect();
    let [canvas, sketch] = panes[..] else {
        panic!("the canvases are side by side: {panes:?}");
    };
    // Drawn with its key: each canvas has a tool bar.
    host.run(&["click", &at(canvas)]);
    host.key("r");
    let corner = (canvas.0 + 80.0, canvas.1 + 60.0);
    host.run(&["drag", &at((canvas.0 - 80.0, canvas.1 - 60.0)), &at(corner)]);
    host.run(&["settle"]);
    shapes_at(&mut host, &[canvas], "it is drawn");

    carry_shape(&mut host, canvas, sketch);
    host.snapshot("a_shape_dragged_over_another_canvas_shows_where_it_lands");
    host.run(&["up"]);
    glide(&mut host);
    assert_eq!(host.count(HELD), 0);
    shapes_at(&mut host, &[sketch], "it moved");

    host.run(&["keydown", "ctrl"]);
    carry_shape(&mut host, sketch, canvas);
    host.run(&["up"]);
    host.run(&["keyup", "ctrl"]);
    glide(&mut host);
    shapes_at(&mut host, &[canvas, sketch], "it is in both");
    host.close();
}

/// The whole pixel at a place, one half way between two being the first.
fn at((x, y): (f32, f32)) -> String {
    format!("{},{}", x.floor(), y.floor())
}

/// Holds the shape at `from`, dragged to `to` on the other canvas, which shows where it lands.
fn carry_shape(host: &mut HostTest, from: (f32, f32), to: (f32, f32)) {
    host.run(&["down", &at(from)]);
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let along = |from: f32, to: f32| from + (to - from) * share;
        host.run(&["move", &at((along(from.0, to.0), along(from.1, to.1)))]);
    }
    host.wait(HELD);
    host.wait("#root.carried");
}

/// Whether the shapes shown have their middles at `expected`, from left to right. The tree says places
/// in whole points, half of one off at most.
fn shapes_at(host: &mut HostTest, expected: &[(f32, f32)], when: &str) {
    let mut shapes: Vec<(f32, f32)> = cards(host)
        .into_iter()
        .map(|(_, place)| middle(place))
        .collect();
    shapes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let near = |(shown, expected): (&(f32, f32), &(f32, f32))| {
        (shown.0 - expected.0).abs() <= 0.5 && (shown.1 - expected.1).abs() <= 0.5
    };
    assert!(
        shapes.len() == expected.len() && shapes.iter().zip(expected).all(near),
        "{when}: {shapes:?}, not {expected:?}"
    );
}
