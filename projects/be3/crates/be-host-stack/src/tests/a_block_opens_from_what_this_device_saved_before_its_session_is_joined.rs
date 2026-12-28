use super::*;

#[test]
fn a_block_opens_from_what_this_device_saved_before_its_session_is_joined() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 4);
    wait_for_count(block, 4);
    flush();
    close(block);
    wait_until("closed the counter and left its session", |shared| {
        !shared.blocks.contains_key(&block) && !shared.leaving
    });

    harness.relay().stall();
    // Down stays down until `retry_now`: the reconnect a lost connection makes at once would
    // otherwise rejoin and send the edit before the test sees it sealed.
    harness.relay().hold_new(true);
    harness.open_until_it_joins(block, CounterContent::CONTENT_TYPE);
    harness.clock.advance(be_block_type_host::EARLY_OPEN);
    wait_for_count(block, 4);
    add(block, 2);
    wait_for_count(block, 6);
    assert!(
        status().connected,
        "the block opened and took an edit before the connection was given up"
    );
    harness.miss_a_ping();
    wait_until("noticed the connection went quiet", |shared| {
        !shared.connected
    });
    wait_for_count(block, 6);
    // Missing the ping moved the clock on by 25 s or more, so the edit may already be past its
    // quiet interval and sealed the moment it was numbered: nothing waits to see it owed.
    harness
        .clock
        .advance(Duration::from_millis(be_sdk_type_guest::QUIET_INTERVAL));
    wait_until("sealed the edit made before joining", |shared| {
        shared.waiting > 0 && shared.owing == 0
    });
    harness.relay().hold_new(false);
    retry_now();
    wait_until("reconnected and sent the edit", |shared| {
        shared.connected && shared.waiting == 0 && !shared.draining
    });

    close(block);
    wait_until("closed the counter again", |shared| {
        !shared.blocks.contains_key(&block)
    });
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 6);
    add(block, 1);
    wait_for_count(block, 7);
    flush_and_send();

    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .expect("the counter opens from the server")
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(7));
}
