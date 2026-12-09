use std::time::Instant;

use be_sim::{Rounds, Run};

use super::*;

/// What a granted instance reports, in rounds, as it echoes through an in-memory peer and sleeps
/// on a held clock its host then moves past the sleep; and the rounds' whole trace.
fn reports_in_rounds(
    run: Run,
) -> (
    Vec<Vec<u8>>,
    Vec<Instant>,
    Vec<Vec<u8>>,
    Vec<be_sim::Stepped>,
) {
    let rounds = Rounds::new(run);
    be_wasm_guest_host::thread::paced(Arc::new(rounds.clone()), || {
        let mut pump = Pump::granting(Capabilities {
            net: Some(Arc::new(be_sim::net::Echo)),
            ..Capabilities::default()
        })
        .paced(Arc::new(rounds.clone()));
        // An instant on the monotonic clock, read from nothing that moves.
        let start = be_wasm_host::Clock::origin() + Duration::from_secs(1);
        pump.server.hold_clock(Some(start));
        let (instance, heard) = pump.run(async {
            let instance = guest::sandbox::Instance::new(
                capabilities_app(),
                Config {
                    grants: vec![api::Grant::Net, api::Grant::Timers],
                    ..app_config()
                },
            );
            instance.started().await.unwrap().expect("the guest starts");
            let commands = ["socket ws://peer", "sleep 50"];
            instance
                .send(commands.map(be_wasm_capabilities_testing::command).to_vec())
                .await
                .unwrap();
            let heard = instance.next().await.unwrap().expect("the guest runs");
            (instance, heard)
        });
        let pending = pump.server.pending_sleeps();
        pump.server
            .hold_clock(Some(start + Duration::from_millis(50)));
        let slept =
            pump.run(async move { instance.next().await.unwrap().expect("the guest runs") });
        (heard, pending, slept, rounds.trace())
    })
}

/// A granted instance in rounds (be-sim) hears its socket's peer, an in-memory echo, in the step
/// that asked, and its sleep only as its host moves the held clock past it: what it reports, the
/// sleep it waits on and the rounds' trace are the same one at a time and in parallel, run after
/// run.
#[test]
fn a_granted_instance_sleeps_and_hears_an_in_memory_peer_alike_in_rounds() {
    let expected = reports_in_rounds(Run::OneAtATime);
    assert_eq!(
        expected.0,
        [b"heard hello".to_vec()],
        "the peer echoed, and the sleep waits on the held clock"
    );
    assert_eq!(
        expected.1,
        [be_wasm_host::Clock::origin() + Duration::from_millis(1050)],
        "the host reads when the sleep falls due"
    );
    assert_eq!(
        expected.2,
        [b"slept".to_vec()],
        "moving the clock past it ends it"
    );
    for run in 0..30 {
        let way = match run % 2 {
            0 => Run::Parallel,
            _ => Run::OneAtATime,
        };
        assert_eq!(reports_in_rounds(way), expected, "run {run}, {way:?}");
    }
}
