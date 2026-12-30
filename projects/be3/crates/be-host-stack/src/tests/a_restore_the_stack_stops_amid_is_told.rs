use super::*;

/// The version a restore reads is yet to come as the stack stops: whoever asked for it is told.
#[test]
fn a_restore_the_stack_stops_amid_is_told() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();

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
