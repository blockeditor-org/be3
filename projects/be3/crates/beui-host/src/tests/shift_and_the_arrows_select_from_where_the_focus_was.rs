use super::*;

#[test]
fn shift_and_the_arrows_select_from_where_the_focus_was() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.click(1, Modifiers::NONE);
    assert_eq!(rows.key(Key::ArrowDown, Modifiers::SHIFT), [1, 2]);
    assert_eq!(rows.key(Key::ArrowDown, Modifiers::SHIFT), [1, 2, 3]);
    assert_eq!(rows.key(Key::ArrowUp, Modifiers::SHIFT), [1, 2]);
    assert_eq!(
        rows.key(Key::ArrowDown, Modifiers::NONE),
        [1, 2],
        "an arrow alone moves the focus alone"
    );
    assert_eq!(
        rows.key(Key::ArrowDown, Modifiers::SHIFT),
        [3, 4],
        "from where it went, Shift selects anew"
    );
    assert_eq!(rows.key(Key::Home, Modifiers::SHIFT), [0, 1, 2, 3]);
    assert_eq!(rows.opened(), [(1, false)]);
}
