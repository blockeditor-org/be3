use super::*;
use crate::worker::ORDER_WAIT;

/// The count that `block`'s newest commit here holds, whatever is kept beside it.
fn committed(block: Uuid) -> Option<i64> {
    let peer = with_shared(|shared| shared.peer.clone()).flatten()?;
    let head = peer.local_head(block)?;
    let content = runtime().block_on(peer.open_commit::<CounterContent>(block, head));
    content.ok().map(|counter| counter.root().value())
}

/// An app that is hidden may be ended, and an update may not read what is kept beside the commits.
/// So with a server gone silent, which got the edit or not, or takes it only later, a commit here
/// holds it within `ORDER_WAIT`, and it counts once when the server is back.
#[test]
fn an_edit_a_silent_server_has_yet_to_order_is_in_a_commit_soon_after_the_app_is_hidden() {
    let silent: [fn(&be_block_fault_relay::Relay); 3] = [
        |relay| relay.stall(),
        |relay| relay.hold_answers(true),
        |relay| relay.hold_requests(true),
    ];
    for silence in silent {
        let harness = Harness::relayed().on_manual_clock();
        harness.connect();
        let block = Uuid::new_v4();
        make(block, CounterContent::CONTENT_TYPE);
        open(block, CounterContent::CONTENT_TYPE);
        add(block, 2);
        wait_for_count(block, 2);
        flush_and_send();

        // The reconnect finds nobody, until the silent connection is let go.
        harness.relay().hold_new(true);
        silence(harness.relay());
        add(block, 3);
        wait_until("the edit is on its way", |held| {
            held.peer
                .as_ref()
                .is_some_and(|peer| peer.open_edits(block).is_some())
        });
        let _kept = background();
        wait_until("a commit holds the edit", |_| {
            harness.clock.advance(ORDER_WAIT / 8);
            committed(block) == Some(5)
        });
        assert!(!status().connected);

        harness.relay().hold_requests(false);
        harness.relay().hold_answers(false);
        harness.relay().hold_new(false);
        add(block, 4);
        crate::retry_now();
        wait_for_count(block, 9);
        flush_and_send();
        let saved = runtime().block_on(async {
            let outside = harness.outside_peer().await;
            outside.open::<CounterContent>(block).await
        });
        let saved = saved.expect("the counter opens from the server");
        assert_eq!(saved.map(|counter| counter.root().value()), Some(9));
    }
}
