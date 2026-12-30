use super::*;

/// The version a restore reads is not on this device, and yet to come as the stack stops: whoever
/// asked for it is told, once.
#[test]
fn a_restore_the_stack_stops_amid_is_told() {
    let harness = Harness::relayed().on_manual_clock();
    let block = Uuid::new_v4();
    let mut outside = Outside::counter(&harness, block);
    outside.add(5);
    outside.seal();
    let peer = outside.peer();
    let first = outside
        .block_on(peer.summary(block))
        .expect("the counter is listed")
        .head
        .expect("the first state is saved");
    outside.add(2);
    outside.seal();
    harness.connect();
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 7);
    flush_and_send();

    let mut asked = harness.relay().count(|_, _| true);
    harness.relay().stall();
    let restored = restoring(block, first);
    let went = runtime()
        .block_on(asked.wait_for(|asked| *asked > 0))
        .is_ok();
    assert!(went, "it asked the server");
    stop_now();
    platform::wait_for_stopped();
    assert!(restored.join().unwrap().is_err());
    let shown = be_host_base::notices::shown().into_iter();
    let told: Vec<String> = shown.map(|notice| notice.message).collect();
    assert_eq!(
        told,
        ["The older version was not restored: the server did not answer in time."]
    );
    be_host_base::notices::clear();
}
