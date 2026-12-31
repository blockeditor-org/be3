use super::*;
use crate::reactive::*;

#[test]
fn a_held_finger_drags_what_it_selected_once_it_moves() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    let carry = |rows: &mut CollectionRows, row: usize| {
        rows.lifted.set(Vec::new());
        let from = rows.at(row);
        rows.hold(row);
        rows.harness
            .touch(TouchPhase::Move, from + Vec2::new(0.0, 3.0));
        rows.harness.frame(Vec::new());
        assert!(
            rows.lifted.with_untracked(Vec::is_empty),
            "a finger is never still"
        );
        let to = from + Vec2::new(0.0, 20.0);
        rows.harness.touch(TouchPhase::Move, to);
        rows.harness.frame(Vec::new());
        rows.harness.touch(TouchPhase::End, to);
        rows.harness.settle();
        rows.lifted.get_untracked()
    };
    assert_eq!(carry(&mut rows, 1), [1]);
    rows.opened();
    rows.tap(2);
    assert_eq!(rows.opened(), [(2, false)], "a tap after a drag opens");

    rows.hold(0);
    rows.let_go(0);
    rows.tap(3);
    assert_eq!(carry(&mut rows, 3), [0, 3], "all that is selected goes");
    assert_eq!(rows.selected.get_untracked(), [0, 3], "and stays selected");
    rows.tap(2);
    assert_eq!(rows.opened(), [(2, false)], "while a tap opens again");

    rows.hold(0);
    rows.let_go(0);
    rows.tap(3);
    let from = rows.at(3);
    rows.hold(3);
    let to = from + Vec2::new(0.0, 20.0);
    rows.harness.touch(TouchPhase::Move, to);
    rows.harness.touch(TouchPhase::Cancel, to);
    rows.harness.settle();
    assert_eq!(rows.selected.get_untracked(), [0, 3], "a drag called off");
    rows.tap(4);
    assert_eq!(
        rows.selected.get_untracked(),
        [0, 3, 4],
        "leaves them selected, and taps putting others in"
    );
}
