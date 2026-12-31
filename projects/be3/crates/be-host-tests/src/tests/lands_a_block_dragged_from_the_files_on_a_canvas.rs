use super::*;

const CARD: &str = "GenericContainer #infinite-canvas.entity.";

/// A checklist's row dragged from the files onto a canvas: the root carries it by its name, the
/// canvas shows the card it would add, and once it is dropped there the checklist is in a card
/// under the pointer, fitted to the size it says it is.
#[test]
fn lands_a_block_dragged_from_the_files_on_a_canvas() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Checklist");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    carry_over_canvas(&mut host, "TreeItem \"Checklist\"", 0.5);
    host.snapshot("shows_a_block_dragged_from_the_files_over_a_canvas");
    host.run(&["up"]);
    host.wait(CARD);
    glide(&mut host);
    assert_eq!(host.count("#infinite-canvas.arriving"), 0);
    let canvas = host.place("#infinite-canvas.canvas");
    let card = host.place(CARD);
    assert!(
        card.0 > canvas.0
            && card.1 > canvas.1
            && card.0 + card.2 < canvas.0 + canvas.2
            && card.1 + card.3 < canvas.1 + canvas.3,
        "the block lands on the canvas: {card:?} in {canvas:?}"
    );
    host.snapshot("be_root_lands_a_block_dragged_from_the_files_on_a_canvas");
    host.close();
}
