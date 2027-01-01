use super::*;

/// The stack stops once the server was sent a restore and before it answered. The device keeps it,
/// as it keeps any edit, so nobody is told that it was not made: it is, once the stack runs again.
#[test]
fn a_restore_sent_as_the_stack_stops_is_made_once_it_runs_again() {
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

    let mut submitted = harness.relay().count(is_submission);
    harness.relay().lose(Some(Arc::new(is_submission)));
    let restored = restoring(block, first);
    let sent = runtime()
        .block_on(submitted.wait_for(|submitted| *submitted > 0))
        .is_ok();
    assert!(sent, "the restore was sent");
    stop_now();
    platform::wait_for_stopped();
    assert!(restored.join().unwrap().is_err());
    assert_eq!(be_host_base::notices::shown().len(), 0);

    harness.relay().lose(None);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 5);
    flush_and_send();
    assert_eq!(count_elsewhere(&harness, block), Some(5));
}
