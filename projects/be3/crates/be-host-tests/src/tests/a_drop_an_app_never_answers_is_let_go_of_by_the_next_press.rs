use super::*;

/// A block dropped on a canvas whose app does not answer stays shown where it was let go, as it
/// may yet be put there, until the next press, and then another can be dragged.
#[test]
fn a_drop_an_app_never_answers_is_let_go_of_by_the_next_press() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Checklist");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let row = "TreeItem \"Checklist\"";

    carry_over_canvas(&mut host, row, 0.5);
    host.run(&["hold", "be3.infinite-canvas"]);
    host.run(&["up"]);
    host.run(&["pause", "2000"]);
    assert_eq!(host.count("#root.carried"), 1, "it waits for the canvas");

    let at = host.place(row);
    let start = (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0);
    host.run(&["down", &format!("{},{}", start.0, start.1)]);
    glide(&mut host);
    host.run(&["move", &format!("{},{}", start.0 + 500.0, start.1)]);
    host.wait("#root.carried");
    host.run(&["key", "Escape"]);
    host.run(&["up"]);
    glide(&mut host);
    host.run(&["hold", "off"]);
    host.close();
}
