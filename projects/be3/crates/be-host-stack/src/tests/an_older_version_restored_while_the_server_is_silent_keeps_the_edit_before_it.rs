use futures_util::FutureExt;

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
    let mut restored = Box::pin(revisions::restore(block, *first.hash().as_bytes()));
    minutes(2);
    wait_until("the restore waits for the server", |shared| {
        shared.held_for_server == 1
    });
    assert_eq!(restored.as_mut().now_or_never(), None);

    harness.relay().hold_requests(false);
    wait_for_count(block, 5);
    assert_eq!(runtime().block_on(restored), Ok(()));
    flush_and_send();
    let history = runtime()
        .block_on(revisions::list(block))
        .expect("history is listed");
    let kept = history.into_iter().any(|entry| {
        let shown = runtime()
            .block_on(revisions::preview(block, entry.commit))
            .expect("a kept version is shown");
        let shown = content(shown).expect("it has content");
        CounterContent::decode(shown.bytes())
            .unwrap()
            .root()
            .value()
            == 7
    });
    assert!(kept, "the edit made before the restore is in no version");
}
