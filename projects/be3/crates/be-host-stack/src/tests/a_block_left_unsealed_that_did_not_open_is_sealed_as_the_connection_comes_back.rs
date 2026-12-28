use super::*;

#[test]
fn a_block_left_unsealed_that_did_not_open_is_sealed_as_the_connection_comes_back() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("opened it", |shared| shared.blocks.contains_key(&block));
    flush_and_send();
    add(block, 5);
    wait_for_count(block, 5);
    kill();

    let joins = |method: be_wasm_ops::MethodId, args: &[u8]| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::decode::<be_block_protocol::server::__args::ServerReadArgs>(args)
                .is_some_and(|asked| {
                    matches!(asked.query, be_block_protocol::Query::Session { .. })
                })
    };
    harness.relay().refuse(Some(std::sync::Arc::new(joins)));
    harness.connect();
    wait_until("tried to open it", |shared| {
        shared.left_by_earlier_run == (0, 1)
    });
    wait_until("noticed the server was gone", |shared| !shared.connected);
    harness.relay().refuse(None);
    retry_now();
    sent_what_was_left();
    stop();

    let other = Device::online(&harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let read = other.runtime.block_on(peer.open::<CounterContent>(block));
    let read = read.expect("the counter opens").expect("it has content");
    assert_eq!(read.root().value(), 5);
}
