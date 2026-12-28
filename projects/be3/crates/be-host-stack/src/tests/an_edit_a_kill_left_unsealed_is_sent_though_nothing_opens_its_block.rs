use super::*;

/// The edit is in this device's journal alone: the next start seals it, offline too, and one
/// killed while it does starts over, counting it once.
#[test]
fn an_edit_a_kill_left_unsealed_is_sent_though_nothing_opens_its_block() {
    let mut harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush_and_send();
    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);
    add(block, 3);
    wait_for_count(block, 5);
    kill();

    harness.connect();
    crash();
    platform::wait_for_stopped();
    harness.connect();
    wait_until("sealed the edit", |shared| {
        shared.waiting > 0 && !shared.blocks.contains_key(&block)
    });
    crash();
    platform::wait_for_stopped();

    harness.start_server();
    harness.connect();
    sent_what_was_left();
    stop();
    settles_at_on_the_server(&harness, block, 5);
}

fn settles_at_on_the_server(harness: &Harness, block: Uuid, count: i64) {
    let other = Device::online(harness);
    let peer = std::sync::Arc::clone(&other.peer.borrow());
    let counter = other.runtime.block_on(peer.open::<CounterContent>(block));
    let counter = counter.expect("the counter opens").expect("it has content");
    assert_eq!(counter.root().value(), count);
}
