use super::*;

/// The app may be ended as soon as it is told that it is kept (`backgrounded`): by then the device
/// holds an edit the server has yet to hear of, on a connection that answers nothing.
#[test]
fn going_to_the_background_is_done_once_the_device_holds_what_was_edited_whatever_the_server_does()
{
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);
    flush_and_send();

    harness.relay().stall();
    add(block, 3);
    let kept = background();
    wait_until("the device holds the edit", |_| kept());
    crash();

    harness.relay().offline(true);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 5);
}
