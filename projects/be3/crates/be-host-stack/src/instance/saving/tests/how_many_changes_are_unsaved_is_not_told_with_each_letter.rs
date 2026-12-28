use super::*;

/// While letters are typed one after another, the last is sent as the next is taken, so how many
/// changes are unsaved goes back and forth with none of them all saved. Told of each, the host
/// would be woken twice a letter and draw a frame for each.
#[test]
fn how_many_changes_are_unsaved_is_not_told_with_each_letter() {
    let telling = Telling::default();
    let mut last = saved();
    let mut told = |losing, time| {
        let now = SavingState { losing, ..typed() };
        let (told, _) = telling.told(now, 0, Some(&last), time, false);
        let changed = told != last;
        last = told;
        changed
    };
    for letter in 0..20 {
        let time = at(letter * 100);
        assert_eq!(told(1, time), letter == 0, "letter {letter}");
        assert!(!told(2, time + at(2)), "letter {letter}");
        assert!(!told(1, time + at(4)), "letter {letter}");
    }
    // One that stays is.
    assert!(!told(2, at(2_000)));
    assert!(told(2, at(2_000) + SETTLED));
}
