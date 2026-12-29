use super::*;

/// What is typed into an open block after its account became a viewer, which the server refuses,
/// is listed among the unsent edits, and the block shows what the server holds. The seal set
/// aside holds an edit the server ordered before too: restored once the account may edit again,
/// each counts once.
#[test]
fn what_is_typed_as_edit_access_is_lost_is_set_aside_and_counts_once_when_restored() {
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
    let why = with_shared(|held| {
        let unsent = held.unsent.iter().find(|unsent| unsent.block == block);
        unsent.map(|unsent| unsent.refused)
    });
    assert_eq!(
        why.flatten(),
        Some(None),
        "this account lost access, no more"
    );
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
    restore_unsent(block);
    wait_until("sent what was restored", |held| {
        !held.unsent.iter().any(|unsent| unsent.block == block)
            && held.waiting == 0
            && !held.draining
    });
    flush_and_send();
    wait_for_count(block, 7);
    let saved = runtime
        .block_on(peer.open::<CounterContent>(block))
        .expect("the sharer opens the counter")
        .map(|counter| counter.root().value());
    assert_eq!(saved, Some(7), "the server's head");
}
