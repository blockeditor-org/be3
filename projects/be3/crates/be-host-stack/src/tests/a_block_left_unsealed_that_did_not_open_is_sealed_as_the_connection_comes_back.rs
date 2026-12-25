use super::*;

use std::sync::atomic::Ordering;

#[test]
fn a_block_left_unsealed_that_did_not_open_is_sealed_as_the_connection_comes_back() {
    let mut harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("opened it", |shared| shared.blocks.contains_key(&block));
    flush_and_send();
    add(block, 5);
    wait_for_count(block, 5);
    kill();

    crate::worker::OPENS_NOTHING.store(true, Ordering::SeqCst);
    harness.connect();
    wait_until("tried to open it", |shared| {
        shared.connected && shared.left_by_earlier_run == (0, 1)
    });
    crate::worker::OPENS_NOTHING.store(false, Ordering::SeqCst);
    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    harness.start_server();
    sent_what_was_left();
    stop();

    let other = Device::online(&harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let read = other.runtime.block_on(peer.open::<CounterContent>(block));
    let read = read.expect("the counter opens").expect("it has content");
    assert_eq!(read.root().value(), 5);
}
