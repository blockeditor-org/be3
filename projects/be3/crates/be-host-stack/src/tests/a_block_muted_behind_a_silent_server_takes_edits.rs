use super::*;

/// How an account is told of a block holds up nothing of the block itself.
#[test]
fn a_block_muted_behind_a_silent_server_takes_edits() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let counter = Uuid::new_v4();
    make(counter, CounterContent::CONTENT_TYPE);
    open(counter, CounterContent::CONTENT_TYPE);
    add(counter, 1);
    wait_for_count(counter, 1);
    flush_and_send();

    harness.relay().stall();
    let muted = set_mute(counter, be_block_protocol::NotifyMode::Off);
    add(counter, 2);
    wait_for_count(counter, 3);
    assert!(
        status().connected,
        "the edit waited for the mute on the silent server"
    );

    harness.relay().cut();
    assert!(runtime().block_on(muted).is_err());
}
