use super::*;

/// The server says nothing from the moment the state a restore replaces is saved: what is typed
/// meanwhile, in the block and elsewhere, shows at once, and history holds it once the block is
/// restored, whatever is saved after it. It keeps what it replaces once, however much is typed.
#[test]
fn typing_goes_on_while_a_restore_waits_for_the_server() {
    let harness = Harness::relayed().on_manual_clock();
    // A save goes over the one before it in its minute: from the restore on, all are in one.
    let start = be_block_commit::now_milliseconds();
    let minutes = |minutes: i64| {
        be_block_commit::pin_now(Some(start + minutes * be_block_commit::MINUTE));
    };
    minutes(0);
    harness.connect();
    let [block, other] = [(); 2].map(|()| Uuid::new_v4());
    for block in [block, other] {
        make(block, CounterContent::CONTENT_TYPE);
        open(block, CounterContent::CONTENT_TYPE);
        add(block, 5);
        wait_for_count(block, 5);
    }
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    add(block, 2);
    wait_for_count(block, 7);
    flush_and_send();

    minutes(1);
    let mut saving = harness.relay().count(seals_the_journal);
    harness
        .relay()
        .hold_requests_at(Arc::new(seals_the_journal));
    let restored = restoring(block, first);
    let saves = runtime()
        .block_on(saving.wait_for(|saving| *saving > 0))
        .is_ok();
    assert!(saves, "it saves what it replaces");
    add(block, 1);
    wait_for_count(block, 8);
    add(other, 1);
    wait_for_count(other, 6);
    assert!(!restored.is_finished());

    harness.relay().hold_requests(false);
    assert_eq!(restored.join().unwrap(), Ok(()));
    wait_for_count(block, 5);
    flush_and_send();
    for count in [15, 25, 35] {
        add(block, 10);
        wait_for_count(block, count);
        flush_and_send();
    }
    assert!(a_version_holds(block, 7));
    assert!(a_version_holds(block, 8));
    let history = runtime().block_on(revisions::list(block));
    let history = history.expect("history is listed").into_iter();
    let names: Vec<String> = history.filter_map(|entry| entry.name).collect();
    assert_eq!(names, ["Before restoring"]);
}
