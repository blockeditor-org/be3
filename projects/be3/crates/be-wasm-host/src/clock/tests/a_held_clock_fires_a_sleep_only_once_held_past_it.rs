use super::*;

/// Held, the clock stands still however long passes: a sleep waits, its host reads when it falls
/// due, and it fires as the host holds the clock there, never before. Let go, it runs on from
/// where it was held, never reading behind it, even held an hour ahead.
#[test]
fn a_held_clock_fires_a_sleep_only_once_held_past_it() {
    let clock = Clock::default();
    // An instant on the monotonic clock, read from nothing that moves.
    let start = Clock::origin() + Duration::from_secs(1);
    clock.hold(Some(start));
    let at = clock.now() + 50_000_000;
    let (fired, heard) = mpsc::channel();
    let sent = fired.clone();
    let _canceled = clock.at(
        at,
        Box::new(move || {
            let _ = sent.send(());
        }),
    );
    let due = start + Duration::from_millis(50);
    assert_eq!(
        clock.pending(),
        [due],
        "its host reads when the sleep falls due"
    );

    clock.hold(Some(due - Duration::from_nanos(1)));
    assert_eq!(
        clock.now(),
        at - 1,
        "a guest reads the clock where it is held"
    );
    assert!(heard.try_recv().is_err(), "a sleep waits short of its time");
    assert_eq!(clock.pending(), [due]);
    // A sleep the clock reached fires as `hold` returns.
    clock.hold(Some(due));
    heard
        .try_recv()
        .expect("the sleep fires once the clock is held at its time");
    assert_eq!(clock.pending(), [], "nothing waits once it fired");

    clock.hold(Some(start + Duration::from_secs(3600)));
    let held = clock.now();
    clock.hold(None);
    assert!(
        clock.now() >= held,
        "let go, the clock does not read behind where it was held"
    );
    // Let go an hour ahead of the monotonic clock, it runs on from there: a sleep a millisecond
    // on fires a millisecond on, not an hour later.
    let _canceled = clock.at(
        clock.now() + 1_000_000,
        Box::new(move || {
            let _ = fired.send(());
        }),
    );
    heard
        .recv_timeout(Duration::from_secs(60))
        .expect("a sleep on a clock let go ahead of real time fires as the clock runs on");
}
