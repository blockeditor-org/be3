use super::*;

/// The second placement is asked while the block is still at the root, so it names nothing to take
/// it out of, and the first is what put it in a folder.
#[test]
fn a_block_placed_twice_in_a_row_ends_only_where_it_was_placed_last() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (first, last) = (folder("First"), folder("Last"));
    let note = block_of(NOTE, "Note", BlockParent::Root);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    for into in [first, last] {
        transfers.queue_placement(&mut host, Change::own(), note, NOTE, into, false);
    }
    step_until(&mut transfers, &mut host, "placed it", str::is_empty);
    wait_listed(last, note, true);
    wait_listed(first, note, false);
    assert_eq!(parent_now(note), Some(BlockParent::Block(last)));
}
