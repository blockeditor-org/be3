use crate::seen::{Moved, Seen};

/// How far a newer `Seen` moved from the last: typing moves what the worker is doing and how much
/// is left to save several times a letter, and what else the page shows once.
#[test]
fn what_only_moves_how_much_is_left_to_save_is_told_from_what_the_page_shows() {
    let last = Seen::default();
    let moved = |change: fn(&mut Seen)| {
        let mut seen = last.clone();
        change(&mut seen);
        seen.moved_from(&last)
    };
    assert_eq!(
        moved(|seen| seen.progress.wakes += 1),
        Some(Moved::Progress)
    );
    assert_eq!(moved(|seen| seen.undurable += 1), Some(Moved::Counts));
    assert_eq!(moved(|_| ()), None);
    let both = |seen: &mut Seen| {
        seen.progress.wakes += 1;
        seen.done += 1;
    };
    assert_eq!(moved(both), Some(Moved::Counts));
    assert_eq!(moved(|seen| seen.connected = true), Some(Moved::Shown));
    let all = |seen: &mut Seen| {
        seen.progress.wakes += 1;
        seen.done += 1;
        seen.signed_out = true;
    };
    assert_eq!(moved(all), Some(Moved::Shown));
}
