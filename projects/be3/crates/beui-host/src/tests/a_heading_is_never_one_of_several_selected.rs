use super::*;
use crate::reactive::*;

#[test]
fn a_heading_is_never_one_of_several_selected() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.headings.set(vec![0, 3]);
    rows.harness.settle();

    assert_eq!(
        rows.click(0, Modifiers::NONE),
        [0],
        "a click opens it, alone"
    );
    assert_eq!(
        rows.click(1, Modifiers::CTRL),
        [1],
        "which ends as others are added"
    );
    assert_eq!(rows.click(3, Modifiers::CTRL), [1]);
    assert_eq!(
        rows.click(5, Modifiers::SHIFT),
        [1, 2, 4, 5],
        "nor does a range start there"
    );
    assert_eq!(rows.click(1, Modifiers::NONE), [1]);
    assert_eq!(
        rows.click(5, Modifiers::SHIFT),
        [1, 2, 4, 5],
        "and it passes it by"
    );
    assert_eq!(rows.key(Key::A, Modifiers::CTRL), [1, 2, 4, 5]);
    rows.opened();

    rows.hold(2);
    rows.let_go(2);
    rows.tap(3);
    rows.hold(3);
    rows.let_go(3);
    rows.tap(4);
    assert_eq!(
        rows.selected.get_untracked(),
        [1, 2, 5],
        "nor does a finger put it in"
    );
    assert_eq!(rows.opened(), [], "or open it");
}
