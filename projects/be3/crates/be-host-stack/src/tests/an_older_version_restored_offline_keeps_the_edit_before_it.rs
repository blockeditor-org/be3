use super::*;

/// Restored offline, an older version replaces an edit made offline, which a version kept on the
/// device holds: shown there, and in the history the server keeps once it is back.
#[test]
fn an_older_version_restored_offline_keeps_the_edit_before_it() {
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

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 2);
    wait_for_count(block, 7);
    minutes(2);
    let restored = revisions::restore(block, *first.hash().as_bytes());
    assert_eq!(runtime().block_on(restored), Ok(()));
    wait_for_count(block, 5);
    flush();
    assert!(a_version_holds(block, 7));
    harness.relay().offline(false);
    retry_now();
    wait_until("reached the server again", |shared| shared.connected);
    flush_and_send();
    assert!(a_version_holds(block, 7));
}
