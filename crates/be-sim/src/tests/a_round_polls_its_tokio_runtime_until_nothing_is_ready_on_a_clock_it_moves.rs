use std::{sync::atomic::Ordering, time::Duration};

use super::*;

/// A round polls the runtime it was given until nothing in it is ready, on the test's thread, and
/// the runtime's clock moves only when it is moved: a sleep never ends on its own.
#[test]
fn a_round_polls_its_tokio_runtime_until_nothing_is_ready_on_a_clock_it_moves() {
    let rounds = Rounds::new(Run::OneAtATime);
    rounds.poll(Polled::new());
    let (send, mut received) = tokio::sync::mpsc::unbounded_channel::<u32>();
    let (echo, mut echoed) = tokio::sync::mpsc::unbounded_channel::<u32>();
    let slept = Arc::new(AtomicBool::new(false));
    rounds.polled().spawn(async move {
        while let Some(number) = received.recv().await {
            // Each hop wakes another task, all of which the round runs.
            let (hop, hopped) = tokio::sync::oneshot::channel();
            tokio::spawn(async move {
                let _ = hop.send(number + 1);
            });
            let _ = echo.send(hopped.await.unwrap());
        }
    });
    rounds.polled().spawn({
        let slept = Arc::clone(&slept);
        async move {
            tokio::time::sleep(Duration::from_secs(60)).await;
            slept.store(true, Ordering::SeqCst);
        }
    });

    send.send(1).unwrap();
    assert!(echoed.try_recv().is_err(), "nothing runs between rounds");
    assert!(!Pacer::step_round(&rounds).unwrap(), "no guest has a step");
    assert_eq!(echoed.try_recv(), Ok(2), "the round ran every hop");
    assert!(
        !slept.load(Ordering::SeqCst),
        "the clock does not move by itself"
    );

    rounds.polled().advance_to(Duration::from_secs(59));
    assert!(!slept.load(Ordering::SeqCst));
    rounds.polled().advance_to(Duration::from_secs(60));
    assert!(
        slept.load(Ordering::SeqCst),
        "moving the clock ends the sleep"
    );
    assert_eq!(
        rounds.polled().threads_started(),
        0,
        "it ran on the test's thread"
    );
}
