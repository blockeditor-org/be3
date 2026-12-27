use super::*;

/// A slide dragged into a folder: the files pane's undo puts it back among the slides, and its
/// redo takes it out again.
#[test]
fn a_slide_out_of_a_presentation_is_taken_back_into_its_place() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (deck, files) = (presentation("Deck"), folder("Files"));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let slides = [(); 3].map(|()| note_in(deck, &mut transfers, &mut host));
    let id = Uuid::from_u128(1);
    let place = BlockCommand::Place {
        change: id.into_bytes(),
        block_type: NOTE.into_bytes(),
        parent: be_host_stack::app_graph::location_of(BlockParent::Block(files), None),
        linked: false,
    };
    transfers.queue(&mut host, EDITOR, slides[1], place);
    step_until(&mut transfers, &mut host, "moved it", str::is_empty);
    wait_lists(deck, &[slides[0], slides[2]]);
    wait_lists(files, &[slides[1]]);

    step_changes(&[id], true, EDITOR, &mut transfers, &mut host);
    wait_lists(deck, &slides);
    wait_lists(files, &[]);
    assert_eq!(parent_now(slides[1]), Some(BlockParent::Block(deck)));

    step_changes(&[id], false, EDITOR, &mut transfers, &mut host);
    wait_lists(deck, &[slides[0], slides[2]]);
    wait_lists(files, &[slides[1]]);
}
