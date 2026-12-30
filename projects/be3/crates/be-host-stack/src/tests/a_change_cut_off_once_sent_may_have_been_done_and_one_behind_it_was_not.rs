use super::*;

/// The server may have made what it was asked for before the connection was lost, so nobody is told
/// to try that again. What waited behind it was never asked for, and a read did nothing.
#[test]
fn a_change_cut_off_once_sent_may_have_been_done_and_one_behind_it_was_not() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let needs = "This needs a connection to the server. Try again once be-host is back online.";
    let runtime = runtime();

    harness.relay().stall();
    let sent = make_contact_link(None);
    let behind = make_contact_link(None);
    wait_until("asks the server", |shared| {
        shared.serving == 2 && shared.starting.load(std::sync::atomic::Ordering::Acquire) == 0
    });
    harness.relay().cut();
    assert_eq!(
        runtime.block_on(sent),
        Err(
            "The connection was lost before the server answered, so this may have been done."
                .to_owned()
        )
    );
    assert_eq!(runtime.block_on(behind), Err(needs.to_owned()));
}
