use be_sdk_worker_echo::{ECHO as WORKER, ECHOED, STOP, STOPPED};

use super::*;

#[test]
fn a_worker_that_stops_fails_what_waits_for_it_and_the_next_call_starts_it_anew() {
    let mut pump = Pump::echo_app();
    let (stopped, waiting, after) = pump.run(async {
        let stopped = WORKER.call(&STOP.to_vec());
        let waiting = WORKER.call(&b"waiting".to_vec());
        (
            stopped.await,
            waiting.await,
            WORKER.call(&b"after".to_vec()).await,
        )
    });
    for failed in [stopped, waiting] {
        let why = failed.expect_err("the worker stopped before it answered");
        assert!(why.contains(STOPPED), "the stop says why: {why}");
    }
    assert_eq!(after, Ok([ECHOED, b"after"].concat()));
}
