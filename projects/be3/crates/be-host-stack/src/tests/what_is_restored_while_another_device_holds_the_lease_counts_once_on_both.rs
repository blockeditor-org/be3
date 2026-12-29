use super::*;

/// What was set aside as edit access was lost is restored while another device holds the lease,
/// which seals and merges for both: the edits arrive once, here and there.
#[test]
fn what_is_restored_while_another_device_holds_the_lease_counts_once_on_both() {
    let harness = Harness::relayed();
    let (peer, runtime, block) = shared_counter(&harness);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    add(block, 2);
    wait_for_count(block, 3);
    runtime.block_on(ordered_by_the_server(&peer, block));
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::View))
        .expect("the sharer makes this account a viewer");
    add(block, 4);
    wait_until("set aside the edit the server refused", |held| {
        held.unsent.iter().any(|unsent| unsent.block == block)
    });
    noticed("among the unsent edits");
    wait_for_count(block, 3);
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::Edit))
        .expect("the sharer makes this account an editor again");
    refetch(Query::Shared);
    wait_until("listed the block as editable again", |held| {
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_edit())
    });

    let personal = harness
        .outside_config()
        .organization(Some(harness.personal()));
    let mut outside = Outside::open(personal, block, false);
    outside.claim();
    outside.until("read the edit in the order", |seen| seen.count == Some(3));
    outside.add(10);
    wait_for_count(block, 13);
    assert!(outside.is_holder());
    restore_unsent(block);
    outside.until("took what was restored", |seen| seen.count == Some(17));
    wait_for_count(block, 17);

    add(block, 100);
    outside.until("had the next edit", |seen| seen.count == Some(117));
    wait_for_count(block, 117);
    outside.seal();
    let saved = runtime
        .block_on(peer.open::<CounterContent>(block))
        .expect("the sharer opens the counter")
        .map(|counter| counter.root().value());
    assert_eq!(saved, Some(117), "the server's head");
}
