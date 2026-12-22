use super::*;

/// The connection drops after the server ordered an edit, and this device seals it offline;
/// meanwhile another device takes the lease, makes one more edit and seals both. The two seals
/// meet as the outbox drains, both holding the first edit: they merge from the seal that holds
/// less (`CommitStore::common_ancestor`). From the commit both were made on, it counted twice.
#[test]
fn an_edit_two_devices_seal_counts_once_as_their_seals_merge() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = counter_with_an_edit_ordered_past_its_seal();
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    flush();
    wait_until("sealed the edit on the device", |shared| shared.waiting > 0);

    let mut outside = Outside::joining(&harness, block);
    outside.until("read the counter", |seen| seen.count == Some(3));
    outside.claim();
    outside.add(8);
    outside.until("counted its own edit", |seen| seen.count == Some(11));
    outside.seal();
    outside.leave();

    harness.relay().offline(false);
    retry_now();
    settles_at(&harness, block, 11);
}
