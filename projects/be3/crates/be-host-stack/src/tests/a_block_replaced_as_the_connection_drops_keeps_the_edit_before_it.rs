use super::*;

use be_block_type_host::UNANSWERED;

/// Content put in place of a block's own would lose an edit the server was sent and never
/// answered, so it is refused, which the person is told, and done once the server is back.
#[test]
fn a_block_replaced_as_the_connection_drops_keeps_the_edit_before_it() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();

    send_unanswered(&harness, || add(block, 2));
    wait_for_count(block, 7);
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    let put = || {
        let blank = CounterContent::default().written();
        replace(block, CounterContent::CONTENT_TYPE, blank);
    };
    put();
    assert!(noticed("was not changed").ends_with(UNANSWERED));
    wait_for_count(block, 7);

    harness.relay().offline(false);
    retry_now();
    wait_until("reached the server again", |shared| shared.connected);
    flush_and_send();
    wait_for_count(block, 7);
    put();
    wait_for_count(block, 0);
}
