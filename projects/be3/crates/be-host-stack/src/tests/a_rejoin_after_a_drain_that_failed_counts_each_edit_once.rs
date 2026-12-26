use super::*;

/// The drain a reconnect starts fails, so the open counter rejoins with its seals still in the
/// outbox, and is answered the server's journal on the commit under them, holding an entry the
/// first seal holds too (`a_block_opened_before_the_outbox_drained_counts_each_edit_once`).
#[test]
fn a_rejoin_after_a_drain_that_failed_counts_each_edit_once() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = counter_with_two_seals_waiting(&harness);
    crate::fail_drains(true);
    harness.relay().offline(false);
    retry_now();
    wait_until("rejoined with the seals still waiting", |shared| {
        shared.connected && !shared.arriving && shared.waiting > 1
    });
    crate::fail_drains(false);
    // Drains the outbox again.
    crate::hold_drains(false);
    settles_at(&harness, block, 7);
}
