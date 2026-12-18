use super::*;

/// A clock handed to an instance of a staged app is the same clock, and the sleeps set through
/// it are that app's: its host reads what that app has next to do apart from every other's.
#[test]
fn an_apps_sleeps_are_told_apart_from_the_others_on_the_clock() {
    let clock = Clock::default();
    let start = Clock::origin() + Duration::from_secs(1);
    clock.hold(Some(start));
    let stack = clock.owned_by("be3.stack");
    let editor = clock.owned_by("be3.text");
    let now = clock.now();
    let _editor = editor.at(now + 10_000_000, Box::new(|| {}));
    let _stack = stack.at(now + 30_000_000, Box::new(|| {}));
    let _root = clock.at(now + 20_000_000, Box::new(|| {}));
    assert_eq!(
        clock.pending(),
        [10, 20, 30].map(|millis| start + Duration::from_millis(millis)),
        "every sleep on the clock"
    );
    assert_eq!(
        clock.pending_of("be3.stack"),
        [start + Duration::from_millis(30)],
        "the stack's own"
    );
    assert_eq!(stack.now(), clock.now(), "the same clock");
}
