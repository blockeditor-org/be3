use super::*;

/// A canvas's card goes over the files as the block it shows: dropped on a folder there, the
/// block moves into the folder and its card leaves the canvas.
#[test]
fn a_card_dragged_out_of_a_canvas_onto_a_folder_moves_its_block_there() {
    let mut host = HostTest::start(Options::default());
    start_adding_folder_to_my_files(&mut host);
    host.type_text("Archive");
    host.key("Enter");
    let folder = "TreeItem \"Archive\"";
    host.wait(folder);
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    add_to_canvas(&mut host, "Checklist");
    host.synced();
    let [(_, card)] = &cards(&mut host)[..] else {
        panic!("the canvas shows the card added to it");
    };

    // Above its content, which takes presses of its own, and clear of its handles.
    let from = (card[0] + card[2] / 3.0, card[1] + 26.0);
    let row = host.place(folder);
    let to = middle([row.0, row.1, row.2, row.3]);
    host.run(&["down", &format!("{},{}", from.0, from.1)]);
    // Past the band at the edge of the canvas, where a drag held pans it for as long as it is there.
    for step in 1..=4 {
        let share = step as f32 / 4.0;
        let x = from.0 + (to.0 - from.0) * share;
        let y = from.1 + (to.1 - from.1) * share;
        host.run(&["move", &format!("{x},{y}")]);
    }
    host.wait("#root.carried");
    host.snapshot("a_card_dragged_out_of_a_canvas_over_a_folder");
    host.run(&["up"]);
    glide(&mut host);
    host.synced();
    assert!(
        cards(&mut host).is_empty(),
        "the card left the canvas:\n{}",
        host.tree()
    );
    if host.count("TreeItem \"Checklist\"") == 0 {
        host.click(folder);
        host.key("ArrowRight");
    }
    host.wait("TreeItem \"Checklist\"");
    host.close();
}
