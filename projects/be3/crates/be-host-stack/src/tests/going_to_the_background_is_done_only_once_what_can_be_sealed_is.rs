use super::*;

/// What no commit holds as the app is ended is sealed as it starts again, which takes work: told
/// it is kept, the app has sealed what it can without the server.
#[test]
fn going_to_the_background_is_done_only_once_what_can_be_sealed_is() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush_and_send();

    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");
    harness.relay().offline(true);
    wait_until("noticed it is offline", |held| !held.connected);
    let head = peer.local_head(block);
    add(block, 3);
    let kept = background();
    wait_until("the device holds the edit", |_| kept());
    assert_ne!(peer.local_head(block), head, "a commit holds the edit");
}
