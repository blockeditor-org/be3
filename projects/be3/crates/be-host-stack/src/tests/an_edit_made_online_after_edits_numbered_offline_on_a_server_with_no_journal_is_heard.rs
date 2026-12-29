use super::*;

/// A block the server holds no journal of, edited while its replica's join is on its way,
/// numbers the edit in this device's own order. The join, answered with no journal, opens the
/// replica on that order, so the server's order, starting at 0, would number an edit made
/// online right after under a number the replica holds already, which it would never hear. The
/// host has the order this device numbered sealed onto the server first, and the edit made
/// online lands after it.
#[test]
fn an_edit_made_online_after_edits_numbered_offline_on_a_server_with_no_journal_is_heard() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    assert_eq!(lost_now(), 0);
    close(block);
    wait_until("the block's replica let go of its session", |shared| {
        !shared.joined.contains(&block)
    });

    // Opened again while the server answers nothing, so its join waits, and edited meanwhile.
    harness.relay().hold_answers(true);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    harness.relay().hold_answers(false);
    wait_until("the block's replica joined its session", |shared| {
        shared.joined.contains(&block)
    });

    add(block, 3);
    wait_for_count(block, 5);
    assert_eq!(lost_now(), 0, "the edit made online is numbered and kept");
    // Its number came after those the replica held, so nothing was taken for one heard already
    // (which only a restart of the order would give again).
    assert_eq!(
        with_shared(|shared| shared.entries_dropped),
        Some(0),
        "no entry came back under a number the replica held"
    );
}
