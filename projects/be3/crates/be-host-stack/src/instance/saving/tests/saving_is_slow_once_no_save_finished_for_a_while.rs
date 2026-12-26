use super::*;

/// Saving is slow once changes stayed unsaved for `SLOW` with no save finishing, and stays so
/// until all is saved, which is told at once. Letters typed on and on, each saved, are never slow.
#[test]
fn saving_is_slow_once_no_save_finished_for_a_while() {
    let telling = Telling::default();
    let slow = |now: SavingState, saves, time| {
        let (told, due) = telling.told(now, saves, Some(&typed()), time, false);
        (told.slow, due)
    };
    for letter in 0..100 {
        let time = at(letter * 100);
        assert_eq!(slow(typed(), 0, time), (false, Some(time + SLOW)));
        assert!(!slow(saved(), 0, time + at(5)).0);
    }
    assert!(!slow(typed(), 0, at(10_000)).0);
    // A save that finishes while others are unsaved starts the wait afresh.
    assert_eq!(slow(typed(), 1, at(13_000)), (false, Some(at(17_000))));
    assert!(!slow(typed(), 1, at(16_999)).0);
    assert_eq!(slow(typed(), 1, at(17_000)), (true, None));
    assert_eq!(slow(typed(), 2, at(18_000)), (true, None));

    let last = SavingState {
        slow: true,
        ..typed()
    };
    let (told, _) = telling.told(saved(), 3, Some(&last), at(18_001), false);
    assert_eq!(told, saved());
}
