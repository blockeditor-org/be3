use super::*;

/// Offline with a full disk, what a restore replaces is not kept: the restore is not made, and what
/// was typed stays as it is.
#[test]
fn a_restore_whose_disk_keeps_nothing_changes_nothing() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    add(block, 2);
    wait_for_count(block, 7);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);

    let disk = Disk::of(&harness);
    disk.full(true);
    assert_eq!(
        restoring(block, first).join().unwrap(),
        Err("This file was not changed.".to_owned())
    );
    wait_for_count(block, 7);
    disk.full(false);
}
