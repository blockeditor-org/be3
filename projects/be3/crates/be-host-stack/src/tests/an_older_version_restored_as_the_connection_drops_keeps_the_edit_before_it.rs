use super::*;

/// The state a restore replaces is kept to go back to with every edit made before it. One the
/// server was sent and never answered is in no version made while cut off from it, so the restore
/// is refused, and done with that edit kept once the server is back.
#[test]
fn an_older_version_restored_as_the_connection_drops_keeps_the_edit_before_it() {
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

    send_unanswered(&harness, || add(block, 2));
    wait_for_count(block, 7);
    let restore = || revisions::restore(block, *first.hash().as_bytes());
    let restored = restore();
    minutes(2);
    harness.relay().offline(true);
    let refused = Err(be_block_type_host::UNANSWERED.to_owned());
    assert_eq!(runtime().block_on(restored), refused);
    add(block, 1);
    wait_for_count(block, 8);
    assert_eq!(runtime().block_on(restore()), refused);

    harness.relay().offline(false);
    retry_now();
    wait_until("reached the server again", |shared| shared.connected);
    flush_and_send();
    wait_for_count(block, 8);
    minutes(3);
    assert_eq!(runtime().block_on(restore()), Ok(()));
    wait_for_count(block, 5);
    flush_and_send();
    assert!(a_version_holds(block, 8));
}
