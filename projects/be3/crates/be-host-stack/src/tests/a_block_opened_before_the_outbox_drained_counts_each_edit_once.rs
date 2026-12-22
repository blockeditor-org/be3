use super::*;

/// The counter is opened as the device comes back, before the outbox sent its seals: its join is
/// answered with the server's journal on the commit under them, holding an entry the first seal
/// holds too. The replica takes that seal as it replays the entry and merges the seal above it in
/// from there (`journal_for`). Merged in from the journal's base, the entry counted twice (9).
#[test]
fn a_block_opened_before_the_outbox_drained_counts_each_edit_once() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = counter_with_two_seals_waiting(&harness);
    close(block);
    wait_until("closed the counter offline", |shared| {
        !shared.blocks.contains_key(&block)
    });
    crate::hold_drains(true);
    harness.relay().offline(false);
    retry_now();
    wait_until("reconnected", |shared| shared.connected);
    open(block, CounterContent::CONTENT_TYPE);
    wait_until("joined with the seals still waiting", |shared| {
        shared.blocks.contains_key(&block)
            && !shared.previewed.contains(&block)
            && shared.waiting > 1
    });
    crate::hold_drains(false);
    settles_at(&harness, block, 7);
}
