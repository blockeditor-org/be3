use super::*;

#[test]
fn ctrl_space_adds_the_focused_item_and_ctrl_a_selects_them_all() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.click(1, Modifiers::NONE);
    rows.opened();
    rows.key(Key::ArrowDown, Modifiers::NONE);
    rows.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(rows.key(Key::Space, Modifiers::CTRL), [1, 3]);
    assert_eq!(
        rows.key(Key::Space, Modifiers::CTRL),
        [1],
        "or takes it out"
    );
    assert_eq!(rows.key(Key::A, Modifiers::CTRL), [0, 1, 2, 3, 4, 5]);
    assert_eq!(rows.opened(), [], "neither opens a row");
    assert_eq!(rows.key(Key::Space, Modifiers::NONE), [3]);
    assert_eq!(rows.opened(), [(3, false)]);
}
