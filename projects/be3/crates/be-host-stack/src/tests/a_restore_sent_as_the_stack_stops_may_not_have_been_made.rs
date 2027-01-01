use super::*;

/// The stack stops once the server was sent a restore and before it answered: whoever asked for it
/// is told that it may not have been made, as the server may take it yet.
#[test]
fn a_restore_sent_as_the_stack_stops_may_not_have_been_made() {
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
    let shown = be_host_base::notices::shown().into_iter();
    let told: Vec<String> = shown.map(|notice| notice.message).collect();
    assert_eq!(
        told,
        ["The older version may not have been restored: the server did not answer in time."]
    );
    be_host_base::notices::clear();
}
