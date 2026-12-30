use super::*;

/// The first change of a block made offline is damaged on this device before it is sent. The
/// person is told so, and finds it among the unsent edits: discarded, the block takes edits, which
/// are sent.
#[test]
fn a_block_whose_first_change_is_damaged_on_this_device_is_offered_to_discard() {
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
    let peer = crate::wait_until("has its peer", |held| held.peer.clone());
    let waiting = peer.pending_commits(block);
    drop(peer);
    stop();
    for commit in waiting {
        let hex = commit.hash().to_hex();
        let objects = harness.directory.join("personal/be-objects");
        let object = objects.join(&hex[..2]).join(&hex[2..]);
        std::fs::write(object, b"torn").expect("the commit is on this device");
    }

    harness.relay().offline(false);
    harness.start_in(personal);
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("told that it may be discarded", |held| {
        let told = held.sync_error.as_deref();
        told.is_some_and(|told| told.contains("among the unsent edits"))
    });
    wait_until("the block says why it does not open", |held| {
        held.unreadable.contains_key(&block)
    });
    let unopened = crate::unopened(block).expect("it does not open");
    assert_eq!(unopened.told, be_block_content::CHANGES_DAMAGED);
    let info = crate::app_graph::answer(be_sdk_api::BlockQuery::Block(block));
    assert_eq!(
        info.first().and_then(|info| info.unreadable),
        None,
        "its own page does not offer to delete it"
    );
    let listed = crate::unsent();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].block, block);
    assert_eq!(listed[0].aside, Some(be_block_client::Unsendable::Damaged));

    discard_listed(block);
    wait_for_count(block, 0);
    add(block, 4);
    wait_for_count(block, 4);
    flush_and_send();
    wait_until("lists and tells nothing more", |held| {
        held.unsent.is_empty() && held.sync_error.is_none() && !held.unreadable.contains_key(&block)
    });
}
