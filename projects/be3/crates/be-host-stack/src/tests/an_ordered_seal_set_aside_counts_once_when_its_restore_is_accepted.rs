use super::*;

/// An edit the server ordered and this device sealed only once offline is set aside with that
/// seal, as this account may no longer edit the block when it is sent, while the server's
/// journal holds the edit too. Editable again, the block opens with the edit from the journal,
/// and the seal restored is taken by the server: the edit counts once.
#[test]
fn an_ordered_seal_set_aside_counts_once_when_its_restore_is_accepted() {
    let harness = Harness::relayed();
    let (peer, runtime, block) = shared_counter(&harness);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("owes a seal for the ordered edit", |shared| {
        shared.owing > 0
    });
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    flush();
    wait_until("sealed the ordered edit on the device", |held| {
        held.waiting > 0
    });
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::View))
        .expect("the sharer makes this account a viewer");
    harness.relay().offline(false);
    retry_now();
    wait_until("set the seal aside", |held| {
        held.unsent.iter().any(|unsent| unsent.block == block)
    });

    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::Edit))
        .expect("the sharer makes this account an editor again");
    refetch(Query::Shared);
    wait_until("listed the block as editable again", |held| {
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_edit())
    });
    close(block);
    wait_until("closed the counter", |held| {
        !held.blocks.contains_key(&block)
    });
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("joined again", |held| {
        held.blocks.contains_key(&block) && !held.previewed.contains(&block)
    });
    add(block, 10);
    wait_until("holds the edit made since", |held| {
        counted(held, block).is_some_and(|count| count >= 11)
    });
    restore_unsent(block);
    wait_until("sent what was restored", |held| {
        !held.unsent.iter().any(|unsent| unsent.block == block)
            && held.waiting == 0
            && !held.draining
    });
    flush_and_send();
    wait_for_count(block, 13);
    let saved = runtime
        .block_on(peer.open::<CounterContent>(block))
        .expect("the sharer opens the counter")
        .map(|counter| counter.root().value());
    assert_eq!(saved, Some(13), "the server's head");
}
