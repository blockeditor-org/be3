use super::*;

/// The server is reached again and says nothing to what the device asks as it attaches. What is
/// typed meanwhile is shown and kept as it is offline, so it is there after a crash, and lands
/// once.
#[test]
fn what_is_typed_while_a_reconnect_waits_on_a_silent_server_survives_a_crash() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let attaches = |method, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::wire::decode::<
                be_wasm_ops::wire::Schema,
                be_block_protocol::server::__args::ServerReadArgs,
            >(args)
            .is_some_and(|asked| matches!(asked.query, be_block_protocol::Query::ServerInfo))
    };
    let mut attaching = harness.relay().count(attaches);
    harness.relay().stall_at(std::sync::Arc::new(attaches));
    harness.relay().offline(false);
    retry_now();
    runtime()
        .block_on(attaching.wait_for(|asked| *asked > 0))
        .expect("the device asks the server as it attaches");
    add(block, 2);
    wait_for_count(block, 3);
    flush();
    wait_until("kept the edit", |shared| shared.waiting > 0);

    crash();
    platform::wait_for_stopped();
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    settles_at(&harness, block, 3);
}
