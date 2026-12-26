use super::*;

#[test]
fn a_collection_whose_items_are_all_disabled_takes_no_keyboard() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.disabled.set((0..6).collect());
    rows.harness.settle();
    rows.key(Key::Tab, Modifiers::NONE);
    assert!(rows.harness.document().input().focused().is_none());
    assert!(rows.click(2, Modifiers::NONE).is_empty());
    assert!(rows.harness.document().input().focused().is_none());
    assert_eq!(rows.opened(), []);
}
