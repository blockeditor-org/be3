use std::future::Future as _;

use super::*;

/// What was made before the app went to the background and what came after are on the disk once it
/// stopped, though the server never answers.
#[test]
fn a_stop_from_the_background_behind_a_silent_server_loses_nothing_made_since() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 1);
    wait_for_count(block, 1);
    flush_and_send();
    let peer = with_shared(|shared| shared.peer.clone())
        .flatten()
        .expect("the stack has a peer");

    harness.relay().stall();
    add(block, 2);
    wait_for_count(block, 3);
    wait_until("kept the edit", |shared| shared.undurable == 0);
    assert!(peer.edits_wait(block));
    let _kept = background();
    assert!(!peer.edits_wait(block), "written as it goes");

    add(block, 4);
    wait_for_count(block, 7);
    wait_until("kept the edit", |shared| shared.undurable == 0);
    assert!(peer.edits_wait(block));
    runtime().block_on(async {
        let mut stopping = std::pin::pin!(crate::stop_and_tell());
        let waits = std::future::poll_fn(|context| {
            std::task::Poll::Ready(stopping.as_mut().poll(context).is_pending())
        });
        assert!(waits.await, "it gives the server a while");
        harness.clock.advance(crate::FLUSH_TIMEOUT);
        stopping.await;
    });
    assert!(!peer.any_waits(), "written as it stops");

    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 7);
}
