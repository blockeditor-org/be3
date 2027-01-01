use super::*;

/// The merge of a restore made offline with what another device saved meanwhile is what the server
/// is sent, so it keeps what the restore replaced.
#[test]
fn an_older_version_restored_offline_keeps_the_edit_before_it_where_another_device_saved() {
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
    runtime().block_on(async {
        let other = harness.outside_peer().await;
        let mut counter = other.open::<CounterContent>(block).await.unwrap().unwrap();
        counter.apply(&Counter::add(10));
        let saved = other.save(block, &counter, Some(first)).await;
        assert!(saved.unwrap().published().is_some());
    });
    minutes(3);

    harness.relay().offline(false);
    retry_now();
    wait_until("reached the server again", |shared| shared.connected);
    flush_and_send();
    wait_for_count(block, 15);
    assert!(a_version_holds(block, 7));
    let commit = |entry: &be_block_protocol::HistoryEntry| entry.pinned.then_some(entry.commit);
    let server = runtime().block_on(async { harness.outside_peer().await.history(block).await });
    let kept = server.unwrap().iter().filter_map(commit).count();
    assert_eq!(kept, 1, "the merge is kept");
}
