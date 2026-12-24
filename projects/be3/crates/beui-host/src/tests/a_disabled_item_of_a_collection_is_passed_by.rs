use super::*;
use crate::reactive::*;

#[test]
fn a_disabled_item_of_a_collection_is_passed_by() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.disabled.set(vec![0, 2]);
    rows.harness.settle();

    for held in [Modifiers::NONE, Modifiers::CTRL] {
        assert!(rows.click(2, held).is_empty(), "a click does nothing");
    }
    assert!(rows.drag(2).is_empty(), "nor does a drag");
    rows.key(Key::Tab, Modifiers::NONE);
    assert_eq!(
        rows.key(Key::Enter, Modifiers::NONE),
        [1],
        "Tab goes past it"
    );
    assert_eq!(
        rows.key(Key::ArrowDown, Modifiers::SHIFT),
        [1, 3],
        "as the arrows do, and it is not selected with those around it"
    );
    assert_eq!(rows.key(Key::A, Modifiers::CTRL), [1, 3, 4, 5]);
    let opened = rows.opened();
    assert_eq!(opened, [(1, false)], "only the enabled row was opened");

    rows.disabled.set(vec![3]);
    rows.harness.settle();
    rows.key(Key::Enter, Modifiers::CTRL);
    rows.key(Key::Enter, Modifiers::NONE);
    assert_eq!(
        rows.opened(),
        [],
        "one disabled while focused opens nothing"
    );
}
