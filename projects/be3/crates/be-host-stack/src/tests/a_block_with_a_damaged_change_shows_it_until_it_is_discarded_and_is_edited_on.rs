use super::*;

/// A change kept to be sent and damaged since holds up its block for good: the person is told so,
/// and the block shows as this device has it until they discard that among the unsent edits. Its
/// open replica then shows what the server has, and takes edits, which are sent.
#[test]
fn a_block_with_a_damaged_change_shows_it_until_it_is_discarded_and_is_edited_on() {
    let harness = Harness::relayed();
    let personal = harness.connect_personal();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    add(block, 2);
    wait_for_count(block, 3);
    flush();
    stop();

    damage_waiting(&harness.directory.join("personal"), block, false);

    harness.start_in(personal);
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("told offline, as it opens", |held| {
        let told = held.sync_error.as_deref();
        !held.connected && told.is_some_and(|told| told.contains("is damaged on this device"))
    });
    stop();

    harness.relay().offline(false);
    harness.start_in(personal);
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("told that a change is damaged", |held| {
        let told = held.sync_error.as_deref();
        told.is_some_and(|told| told.contains("Discard it among the unsent edits"))
    });
    wait_for_count(block, 3);
    let listed = crate::unsent();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].block, block);
    assert_eq!(listed[0].aside, Some(be_block_client::Unsendable::Damaged));
    assert!(!listed[0].unmade);

    crate::discard_unsent(block);
    wait_for_count(block, 1);
    add(block, 4);
    wait_for_count(block, 5);
    flush_and_send();
    wait_until("lists and tells nothing more", |held| {
        held.unsent.is_empty() && held.sync_error.is_none()
    });
}
