use super::*;

/// The device's disk is full as edits are made offline: they stay and show, the app says they are
/// not saved and why, and they are written once there is room.
#[test]
fn edits_a_full_disk_takes_no_more_of_are_told_unsaved_and_written_once_it_does() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("went offline", |shared| !shared.connected);
    written_down(&harness);

    let disk = Disk::of(&harness);
    disk.full(true);
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("kept the edit", |shared| shared.undurable == 0);
    wait_until("could not write it", |shared| {
        harness.clock.advance(crate::worker::WRITTEN_AFTER);
        shared.write_error.is_some()
    });
    assert_eq!(status().unsaved, 1);
    assert!(matches!(
        status().sync_state(),
        be_wasm_stack_api::SyncState::Failed(_)
    ));
    assert!(lost_now() > 0, "closing now would lose it");
    add(block, 4);
    wait_for_count(block, 7);

    disk.full(false);
    wait_until("wrote them", |shared| {
        harness.clock.advance(crate::worker::WRITTEN_AFTER);
        shared.write_error.is_none() && shared.undurable == 0 && shared.unwritten == 0
    });
    assert_eq!(status().unsaved, 0);
    assert_eq!(count_of(block), Some(7));
}
