use super::*;

/// The disk is full, so what a restore replaces is not kept: the restore is refused, and what is
/// typed stays as it is.
#[test]
fn a_restore_whose_disk_keeps_nothing_changes_nothing() {
    let harness = Harness::start().on_manual_clock();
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

    let disk = Disk::of(&harness);
    disk.full(true);
    let refused = runtime().block_on(revisions::restore(block, *first.hash().as_bytes()));
    assert_eq!(
        refused,
        Err("What this file holds now could not be kept in its history.".to_owned())
    );
    wait_for_count(block, 7);
    disk.full(false);
}
