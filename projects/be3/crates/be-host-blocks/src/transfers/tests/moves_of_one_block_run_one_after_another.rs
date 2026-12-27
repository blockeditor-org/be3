use super::*;

/// Asked for before the first is made, the second takes the block from where the first put it.
#[test]
fn moves_of_one_block_run_one_after_another() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let [from, first, second] = ["From", "First", "Second"].map(folder);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(from, &mut transfers, &mut host);

    let source = SidebarDragSource::Block(from);
    for to in [first, second] {
        transfers.queue_move(&mut host, Change::own(), note, NOTE, source, to, false);
    }
    step_until(&mut transfers, &mut host, "made both", str::is_empty);
    wait_listed(second, note, true);
    wait_listed(first, note, false);
    wait_listed(from, note, false);
    let parent = be_host_stack::node(note).and_then(|note| note.parent);
    assert_eq!(parent, Some(BlockParent::Block(second)));
}
