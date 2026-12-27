use super::*;

/// The destination has the block by the time its source says it lets go of nothing: it is taken
/// out of there again.
#[test]
fn a_move_its_source_refuses_leaves_the_block_where_it_was() {
    use be_type_example_counter::CounterContent;
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let files = folder("Files");
    let counter = block_of(CounterContent::CONTENT_TYPE, "Counter", BlockParent::Root);
    let note = block_of(NOTE, "Note", BlockParent::Block(counter));
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());

    let source = SidebarDragSource::Block(counter);
    transfers.queue_move(&mut host, Change::own(), note, NOTE, source, files, false);
    step_until(&mut transfers, &mut host, "asked the source", |stages| {
        stages.contains("taking out")
    });
    wait_listed(files, note, true);
    step_until(&mut transfers, &mut host, "put it back", str::is_empty);
    assert!(refused("Counter can't let go of Note"));
    wait_listed(files, note, false);
    let parent = be_host_stack::node(note).and_then(|note| note.parent);
    assert_eq!(parent, Some(BlockParent::Block(counter)));
}
