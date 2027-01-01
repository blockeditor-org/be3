use super::*;
use crate::worker::ORDER_WAIT;

/// A flush whose edits the server orders leaves the connection be, however long ago that was, and
/// so does one that waits for no edit of this device's.
#[test]
fn an_app_hidden_while_the_server_answers_keeps_its_connection() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush_and_send();
    let opened = connection();

    add(block, 3);
    let kept = background();
    crate::lifecycle(be_wasm_host_types::Lifecycle::Foreground);
    wait_until("the device holds the edit", |_| kept());
    wait_for_count(block, 5);
    flush_and_send();
    harness.clock.advance(ORDER_WAIT);
    add(block, 4);
    wait_for_count(block, 9);
    flush_and_send();
    assert!(std::sync::Arc::ptr_eq(&opened, &connection()));
}

fn connection() -> std::sync::Arc<be_block_client::connection::Connection> {
    with_shared(|shared| shared.connection.clone())
        .flatten()
        .expect("the stack is connected")
}
