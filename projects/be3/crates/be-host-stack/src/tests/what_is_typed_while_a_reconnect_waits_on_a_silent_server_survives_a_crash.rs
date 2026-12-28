use super::*;

/// The server is reached again and says nothing to what the device asks as it attaches. What is
/// typed meanwhile is shown and kept as it is offline, so it is there after a crash, and lands
/// once.
#[test]
fn what_is_typed_while_a_reconnect_waits_on_a_silent_server_survives_a_crash() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    harness.reconnect_unanswered();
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
