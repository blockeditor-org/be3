use super::*;

#[test]
fn an_idle_peer_never_wakes_its_worker() {
    let harness = Harness::start().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();

    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    flush();
    // What it heard as it connected is written, and then nothing is left to wake for.
    let settled =
        crate::wait_until(
            "parked the worker with no timer to wake itself",
            |shared| match shared.parked? {
                Some(at) => {
                    harness
                        .clock
                        .advance(at.saturating_sub(harness.clock.now()));
                    None
                }
                None => Some(shared.wakes),
            },
        );

    let mut due = crate::wait_until("connected, with a ping due", |shared| {
        shared
            .connected
            .then(|| shared.connection_due.clone())
            .flatten()
    });
    let lapse = 2 * crate::worker::OUTBOX_RETRY
        .max(Duration::from_millis(be_sdk_type_guest::QUIET_INTERVAL));
    let until = harness.clock.now() + lapse;
    while harness.clock.now() < until {
        let at = *due.borrow_and_update();
        harness
            .clock
            .advance(at.saturating_sub(harness.clock.now()));
        runtime()
            .block_on(due.wait_for(|next| *next == at + be_block_client::connection::PING_INTERVAL))
            .expect("the connection answers its pings");
    }

    let woke = crate::wait_until("parked the worker again", |shared| {
        shared.parked.map(|_| shared.wakes)
    });
    assert_eq!(
        woke, settled,
        "the worker woke without being asked while the connection pinged"
    );
}
