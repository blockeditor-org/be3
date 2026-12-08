use super::*;

/// Held, the clock stands still however long passes: a sleep waits, its host reads when it falls
/// due, and it fires once the host holds the clock there, never before; the clock never reads
/// behind where it was held, even let go.
#[test]
fn a_held_clock_fires_a_sleep_only_once_held_past_it() {
    let clock = Clock::default();
    let start = Instant::now();
    clock.hold(Some(start));
    let at = clock.now() + 50_000_000;
    let (fired, heard) = mpsc::channel();
    let _canceled = clock.at(
        at,
        Box::new(move || {
            let _ = fired.send(());
        }),
    );
    let due = start + Duration::from_millis(50);
    assert_eq!(clock.pending(), [due], "its host reads when the sleep falls due");

    clock.hold(Some(due - Duration::from_nanos(1)));
    assert_eq!(clock.now(), at - 1, "a guest reads the clock where it is held");
    assert_eq!(clock.pending(), [due], "a sleep waits short of its time");
    clock.hold(Some(due));
    heard
        .recv_timeout(Duration::from_secs(10))
        .expect("the sleep fires once the clock is held at its time");
    assert_eq!(clock.pending(), [], "nothing waits once it fired");

    clock.hold(Some(start + Duration::from_secs(3600)));
    let held = clock.now();
    clock.hold(None);
    assert!(
        clock.now() >= held,
        "let go, the clock does not read behind where it was held"
    );
}
