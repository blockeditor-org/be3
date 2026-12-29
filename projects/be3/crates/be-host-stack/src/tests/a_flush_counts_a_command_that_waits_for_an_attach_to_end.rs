use super::*;

/// A change of access asked for while the device attaches waits for the attach: a window closed
/// meanwhile counts it as unsaved, so closing asks rather than dropping it unanswered.
#[test]
fn a_flush_counts_a_command_that_waits_for_an_attach_to_end() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();

    harness.reconnect_unanswered();
    let (changed, answered) = std::sync::mpsc::channel();
    set_access(
        block,
        harness.account,
        be_block_graph::Access::View,
        move |reply| {
            let _ = changed.send(reply.is_ok());
        },
    );
    assert_eq!(
        lost_now(),
        1,
        "the change of access waiting for the attach is unsaved"
    );

    harness.relay().offline(true);
    assert_eq!(answered.recv(), Ok(false), "it is refused as offline");
    assert_eq!(lost_now(), 0, "nothing waits once it was answered");
}
