use super::*;

/// A flush, which the app going to the background sends (as a browser tab does as it closes),
/// leaves the stack able to end now while it waits its turn: it only keeps what the open blocks
/// hold already, so the run is not marked as ending mid-work and the account opens again at the
/// next start (be-host-core's clean mark). An edit waiting its turn does not.
#[test]
fn a_flush_waiting_its_turn_leaves_the_stack_able_to_end_and_an_edit_does_not() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    assert_eq!(lost_now(), 0);
    assert!(could_end_now(), "the stack is settled with nothing unsaved");

    // The worker takes no command while the device's storage is held.
    worker::hold_saves(true);
    backgrounded(|| {});
    assert!(
        could_end_now(),
        "a flush waiting its turn is no work the run could end midway"
    );
    add(block, 2);
    assert!(!could_end_now(), "an edit waiting its turn is");

    worker::hold_saves(false);
    wait_for_count(block, 2);
    assert_eq!(lost_now(), 0);
    assert!(could_end_now(), "the edit is kept and the flush done");
}
