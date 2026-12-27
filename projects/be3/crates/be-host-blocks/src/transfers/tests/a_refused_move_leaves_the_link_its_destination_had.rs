use super::*;

#[test]
fn a_refused_move_leaves_the_link_its_destination_had() {
    use be_type_example_counter::CounterContent;
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let files = folder("Files");
    let counter = block_of(CounterContent::CONTENT_TYPE, "Counter", BlockParent::Root);
    let note = block_of(NOTE, "Note", BlockParent::Block(counter));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    transfers.queue_placement(&mut host, Change::own(), note, NOTE, files, true);
    step_until(&mut transfers, &mut host, "linked the note", str::is_empty);
    wait_listed(files, note, true);

    let source = SidebarDragSource::Block(counter);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, files, false);
    step_until(&mut transfers, &mut host, "put it back", str::is_empty);
    assert!(refused("Counter can't let go of Note"));
    be_host_stack::flush_and_send();
    wait_listed(files, note, true);
    let parent = be_host_stack::node(note).and_then(|note| note.parent);
    assert_eq!(parent, Some(BlockParent::Block(counter)));
}
