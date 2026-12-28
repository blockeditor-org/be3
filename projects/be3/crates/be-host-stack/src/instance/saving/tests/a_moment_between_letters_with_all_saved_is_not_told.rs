use super::*;

/// Letters typed while others wait to be kept have more and more unsaved, which is told now and
/// then. That all is saved for a moment between two of them is not, however long that went on.
#[test]
fn a_moment_between_letters_with_all_saved_is_not_told() {
    let telling = Telling::default();
    let mut last = saved();
    let mut told = |now: SavingState, time| {
        last = telling.told(now, 0, Some(&last), time, false).0;
        last.clone()
    };
    let losing = |losing| SavingState { losing, ..typed() };
    assert_eq!(told(losing(1), at(0)), losing(1));
    assert_eq!(told(losing(2), at(100)), losing(1));
    assert_eq!(told(losing(3), at(590)), losing(1));
    assert_eq!(told(saved(), at(605)), losing(1));
    assert_eq!(told(losing(3), at(610)), losing(1));
    assert_eq!(told(losing(4), at(610) + SETTLED), losing(4));
}
