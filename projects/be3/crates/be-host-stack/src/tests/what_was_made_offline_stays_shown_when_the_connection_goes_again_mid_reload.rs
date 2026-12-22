use super::*;

/// Back online, an edit made offline was sent as a commit, and the block opened again on the
/// server's older head is about to take that commit in, by a reload it submits, when the
/// connection goes again. The edit shows at once, the clock standing still, and so does one
/// typed after it.
#[test]
fn what_was_made_offline_stays_shown_when_the_connection_goes_again_mid_reload() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 2);
    wait_for_count(block, 3);
    flush();

    let submits = |method, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_SEND
            && be_wasm_ops::wire::decode::<
                be_wasm_ops::wire::Schema,
                be_block_protocol::server::__args::ServerSendArgs,
            >(args)
            .is_some_and(|sent| {
                matches!(
                    sent.target,
                    be_block_protocol::Target::Session {
                        kind: be_block_protocol::SessionSend::Ordered(_),
                        ..
                    }
                )
            })
    };
    let mut submitted = harness.relay().count(submits);
    harness
        .relay()
        .hold_requests_at(std::sync::Arc::new(submits));
    harness.relay().offline(false);
    retry_now();
    runtime()
        .block_on(submitted.wait_for(|sent| *sent > 0))
        .expect("the replica submits its reload");
    harness.relay().offline(true);
    wait_until("noticed the server was gone again", |shared| {
        !shared.connected
    });
    wait_for_count(block, 3);
    add(block, 4);
    wait_for_count(block, 7);

    harness.relay().offline(false);
    retry_now();
    wait_until("sent what was made offline", |shared| {
        shared.connected && shared.waiting == 0 && !shared.arriving && !shared.draining
    });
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
    assert_eq!(saved, Some(7), "the server's head");
}
