use super::*;

/// A move sent before a flush that waits its turn behind a command on a silent server is not
/// saved yet: the flush counts it, so closing asks rather than losing it.
#[test]
fn a_flush_counts_a_move_that_waits_behind_a_command_on_a_silent_server() {
    let harness = Harness::relayed();
    harness.connect();
    let counter = Uuid::new_v4();
    make(counter, CounterContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    add(counter, 1);
    wait_for_count(counter, 1);
    assert_eq!(lost_now(), 0);

    harness.relay().stall();
    let (listed, answered) = std::sync::mpsc::channel();
    list_access(counter, move |access| {
        let _ = listed.send(access.is_ok());
    });
    wait_until("the lane holds the counter", |shared| shared.serving > 0);
    // It needs the counter, which the lane holds, so it waits there.
    set_parent(counter, be_block_graph::BlockParent::Root);
    assert!(
        lost_now() >= 1,
        "the move waiting behind the command on the silent server is unsaved"
    );

    harness.relay().cut();
    let _ = answered.recv();
    wait_until("moved the counter", |held| {
        let node = held.graph.get(counter);
        node.is_some_and(|node| node.parent == Some(be_block_graph::BlockParent::Root))
    });
    assert_eq!(
        lost_now(),
        0,
        "the move ran once the lane let the counter go"
    );
}
