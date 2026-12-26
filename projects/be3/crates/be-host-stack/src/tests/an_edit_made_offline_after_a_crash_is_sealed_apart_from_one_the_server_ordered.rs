use super::*;

/// The device stops after the server ordered an edit and before a seal held it, and starts again
/// offline, where another edit is made. The first is sealed by itself (`Boundary`), as the
/// server's order, and trims the server's journal; the second is sealed on it. One seal of both
/// counted this device's order, so the journal stayed under it with the first edit's entry, and
/// the replica that rejoined counted that edit twice (9).
#[test]
fn an_edit_made_offline_after_a_crash_is_sealed_apart_from_one_the_server_ordered() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = counter_with_an_edit_ordered_past_its_seal();
    crash();
    platform::wait_for_stopped();

    harness.relay().offline(true);
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
    add(block, 4);
    wait_for_count(block, 7);
    flush();
    wait_until("sealed each edit by itself", |shared| shared.waiting > 1);
    harness.relay().offline(false);
    retry_now();
    settles_at(&harness, block, 7);
}
