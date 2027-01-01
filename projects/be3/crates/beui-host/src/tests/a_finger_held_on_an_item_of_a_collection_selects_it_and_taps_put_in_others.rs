use super::*;
use crate::reactive::*;

#[test]
fn a_finger_held_on_an_item_of_a_collection_selects_it_and_taps_put_in_others() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    let picked = |rows: &CollectionRows| rows.selected.get_untracked();
    rows.tap(0);
    assert_eq!(rows.opened(), [(0, false)], "a tap opens a row");

    rows.hold(1);
    assert_eq!(picked(&rows), [1], "a hold selects the row before it lifts");
    rows.let_go(1);
    assert_eq!(picked(&rows), [1]);
    rows.tap(3);
    rows.tap(4);
    assert_eq!(picked(&rows), [1, 3, 4], "taps put rows in");
    rows.tap(3);
    assert_eq!(picked(&rows), [1, 4], "or take them out");
    rows.hold(5);
    rows.let_go(5);
    assert_eq!(picked(&rows), [1, 4, 5], "as another hold puts one in");
    rows.hold(4);
    rows.let_go(4);
    assert_eq!(picked(&rows), [1, 4, 5], "and leaves one that is in");
    assert_eq!(rows.opened(), [], "none of it opens a row");

    for row in [1, 4, 5] {
        rows.tap(row);
    }
    assert!(picked(&rows).is_empty());
    rows.tap(2);
    assert_eq!(rows.opened(), [(2, false)], "with none left, a tap opens");

    rows.disabled.set(vec![3]);
    rows.harness.settle();
    rows.hold(3);
    rows.let_go(3);
    assert_eq!(picked(&rows), [2], "a disabled row is not selected");
    rows.tap(1);
    assert_eq!(rows.opened(), [(1, false)]);

    rows.hold(5);
    rows.let_go(5);
    rows.tap(4);
    rows.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    rows.harness.settle();
    assert_eq!(picked(&rows), [4, 5], "back leaves them selected");
    rows.tap(1);
    assert_eq!(rows.opened(), [(1, false)], "and a tap opens again");
    assert_eq!(picked(&rows), [1]);
}
