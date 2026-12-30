use super::*;

/// The stack stops while a restore waits for the server to take the state it replaces: this device
/// has all it needs, so the restore is done, and nobody is told that it was not.
#[test]
fn a_restore_the_stack_stops_amid_keeping_what_it_replaces_is_finished() {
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

    let mut saving = harness.relay().count(seals_the_journal);
    harness
        .relay()
        .hold_requests_at(Arc::new(seals_the_journal));
    let restored = restoring(block, first);
    let saves = runtime()
        .block_on(saving.wait_for(|saving| *saving > 0))
        .is_ok();
    assert!(saves, "it saves what it replaces");
    stop_now();
    platform::wait_for_stopped();
    let _ = restored.join().unwrap();
    assert!(be_host_base::notices::shown().is_empty());

    harness.relay().hold_requests(false);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 5);
    flush_and_send();
    assert!(a_version_holds(block, 7));
}
