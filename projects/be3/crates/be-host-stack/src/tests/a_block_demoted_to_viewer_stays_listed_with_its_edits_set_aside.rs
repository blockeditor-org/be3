use super::*;

/// Edits made to a block whose edit access was taken away meanwhile are set aside among the
/// unsent edits, but the block is still on the server and this account can still see it: it
/// stays in the files, unlike one the server refused to make.
#[test]
fn a_block_demoted_to_viewer_stays_listed_with_its_edits_set_aside() {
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
    refetch(Query::Shared);
    wait_until("listed what is shared again", |held| {
        held.graph.ready(Query::Shared)
    });
    assert!(
        crate::wait_until("read whether the block is listed", |held| Some(
            held.graph.get(block).is_some()
        )),
        "the block this account can still see left the files"
    );
}
