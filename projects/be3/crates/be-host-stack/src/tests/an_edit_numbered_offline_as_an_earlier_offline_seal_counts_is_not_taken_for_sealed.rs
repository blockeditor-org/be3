use super::*;

/// An edit made offline is sealed as number 2 of the device's own order and sent. The connection
/// goes again before the server started its journal from that commit, so the next edit is number 2
/// of another order of the device's own: the seal does not hold it, and it reaches the server.
#[test]
fn an_edit_numbered_offline_as_an_earlier_offline_seal_counts_is_not_taken_for_sealed() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 2);
    wait_for_count(block, 3);
    flush();

    let mut trimmed = harness.relay().count(seals_the_journal);
    harness
        .relay()
        .hold_requests_at(std::sync::Arc::new(seals_the_journal));
    harness.relay().offline(false);
    retry_now();
    runtime()
        .block_on(trimmed.wait_for(|trimmed| *trimmed > 0))
        .expect("the replica starts the journal from the seal");
    harness.relay().offline(true);
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    harness.relay().hold_requests(false);
    add(block, 4);
    wait_until("holds the edit", |shared| {
        counted(shared, block).is_some_and(|count| count >= 5)
    });
    // What was lost with the connection is asked again on its timer.
    harness.clock.advance(std::time::Duration::from_secs(5));
    wait_until("ran the commands", |shared| shared.pending() == 0);
    flush();
    harness.relay().offline(false);
    retry_now();
    wait_until("sent everything", |shared| {
        shared.connected && shared.waiting == 0 && !shared.arriving
    });
    flush_and_send();
    let saved = runtime().block_on(async {
        harness
            .outside_peer()
            .await
            .open::<CounterContent>(block)
            .await
            .unwrap()
            .map(|counter| counter.root().value())
    });
    assert_eq!(saved, Some(7), "the server's head");
}
