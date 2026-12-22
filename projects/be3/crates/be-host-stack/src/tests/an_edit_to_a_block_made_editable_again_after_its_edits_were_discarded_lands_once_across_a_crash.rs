use super::*;

/// A block whose local edits were discarded once this account was made a viewer is made
/// editable again while this device still lists it as a viewer's: an edit made then waits
/// until the device keeps it, as it may edit the block again, rather than going out unkept,
/// and survives a crash to land once.
#[test]
fn an_edit_to_a_block_made_editable_again_after_its_edits_were_discarded_lands_once_across_a_crash()
{
    let harness = Harness::relayed();
    let (peer, runtime, block) = shared_counter(&harness);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    add(block, 2);
    wait_for_count(block, 3);
    flush();
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::View))
        .expect("the sharer makes this account a viewer");

    harness.relay().offline(false);
    retry_now();
    wait_until("set the edits made meanwhile aside", |held| {
        held.unsent
            .iter()
            .any(|unsent| unsent.block == block && unsent.refused.is_none())
    });
    crate::discard_unsent(block);
    wait_until("discarded the unsent edits and closed the block", |held| {
        !held.unsent.iter().any(|unsent| unsent.block == block) && !held.blocks.contains_key(&block)
    });
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::Edit))
        .expect("the sharer makes this account an editor again");
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 1);
    add(block, 10);
    wait_for_count(block, 11);
    refetch(Query::Shared);
    wait_until("listed the block as editable again", |held| {
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_edit())
    });
    wait_until("had the edit held by the server", |held| {
        held.undurable == 0
    });

    crash();
    platform::wait_for_stopped();
    harness.start_in(harness.personal());
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 11);
    flush_and_send();
    assert_eq!(count_of(block), Some(11), "the edit landed once");
}
