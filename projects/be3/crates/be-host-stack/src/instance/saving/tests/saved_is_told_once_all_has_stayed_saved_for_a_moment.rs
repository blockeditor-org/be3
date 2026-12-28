use super::*;

/// Letters typed one after another, each kept by this device and then with the server a few
/// milliseconds later, change once what `saving` tells, and once more when they stop. A host that
/// closes is told at once.
#[test]
fn saved_is_told_once_all_has_stayed_saved_for_a_moment() {
    let telling = Telling::default();
    let mut last = saved();
    let mut told_so = |now: SavingState, time, at_once| {
        let (told, due) = telling.told(now, 0, Some(&last), time, at_once);
        let changed = told != last;
        last = told;
        (changed, due)
    };
    let mut told = |now, time| told_so(now, time, false);
    for letter in 0..100 {
        let time = at(letter * 100);
        assert_eq!(told(typed(), time).0, letter == 0, "letter {letter}");
        for (now, after) in [(kept(), 3), (saved(), 5)] {
            let (changed, due) = told(now, time + at(after));
            assert!(!changed, "letter {letter}");
            assert_eq!(due, Some(time + at(after) + SETTLED));
        }
    }
    let settled = at(9_905) + SETTLED;
    assert!(!told(saved(), settled - at(1)).0);
    assert_eq!(told(saved(), settled), (true, None));

    assert!(told(typed(), at(20_000)).0);
    assert!(!told(saved(), at(20_005)).0);
    // Back from being offline, that all is saved is news.
    let offline = SavingState {
        sync: SyncState::Offline(1),
        ..typed()
    };
    assert!(told(offline, at(30_000)).0);
    assert_eq!(told(saved(), at(30_005)), (true, None));

    // While whoever asked waits for it, at once, however often more is to be saved.
    for time in [40_000, 40_010] {
        assert!(told_so(typed(), at(time), true).0);
        assert_eq!(told_so(saved(), at(time + 5), true), (true, None));
    }
}
