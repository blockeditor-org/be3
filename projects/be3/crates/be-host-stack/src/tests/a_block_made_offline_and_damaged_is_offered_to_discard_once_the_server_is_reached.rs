use super::*;
use crate::graph::Listing;

/// The making of a block that waits damaged may have reached the server with its answer lost, so
/// it is offered to discard only once the server was asked: until then it is listed nowhere, and
/// shows as it is. Discarded, the block is gone, and what this device answered of it before, landing
/// after, does not bring it back.
#[test]
fn a_block_made_offline_and_damaged_is_offered_to_discard_once_the_server_is_reached() {
    let harness = Harness::relayed();
    let personal = harness.connect_personal();
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush();
    stop();
    damage_waiting(&harness.directory.join("personal"), block, true);

    harness.start_in(personal);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 1);
    assert_eq!(crate::unsent().len(), 0);

    harness.relay().offline(false);
    retry_now();
    wait_until("told that it may be discarded", |held| {
        let told = held.sync_error.as_deref();
        told.is_some_and(|told| told.contains("among the unsent edits")) && !held.unsent.is_empty()
    });
    let listed = crate::unsent();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].block == block);

    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    let since = peer.sent_since();
    let before = peer.known_summary(block).expect("this device has it");
    let landing = || {
        let answer = (Listing::Block(block), vec![before.clone()], before.changed);
        crate::worker::listed_nodes(&peer, vec![answer], since)
    };
    assert_eq!(landing()[0].1.len(), 1);
    discard_listed(block);
    wait_until("lists and shows nothing more of it", |held| {
        held.unsent.is_empty() && held.graph.get(block).is_none()
    });
    wait_until("closed it, and says nothing went wrong", |held| {
        !held.blocks.contains_key(&block) && !held.graph.fetching() && held.error.is_none()
    });
    assert!(landing()[0].1.is_empty());
}
