use super::*;

/// The state a restore replaces is kept to go back to with every edit made before it, one the
/// server has yet to order too: the restore waits for that.
#[test]
fn an_older_version_restored_while_the_server_is_silent_keeps_the_edit_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    // History keeps a state per minute, so each saved state below is a minute after the last.
    let start = be_block_commit::now_milliseconds();
    let minutes = |minutes: i64| {
        be_block_commit::pin_now(Some(start + minutes * be_block_commit::MINUTE));
    };
    minutes(0);
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    minutes(1);

    harness.relay().hold_requests(true);
    add(block, 2);
    wait_for_count(block, 7);
    let restored = restoring(block, first);
    minutes(2);

    harness.relay().hold_requests(false);
    assert_eq!(restored.join().unwrap(), Ok(()));
    wait_for_count(block, 5);
    flush_and_send();
    assert!(a_version_holds(block, 7));
    let history = runtime().block_on(revisions::list(block));
    let history = history.expect("history is listed").into_iter();
    let names: Vec<String> = history.filter_map(|entry| entry.name).collect();
    assert_eq!(names, ["Before restoring"]);
}
