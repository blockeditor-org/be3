use super::*;
use crate::reactive::*;

#[test]
fn a_middle_click_and_ctrl_enter_open_an_item_beside_and_select_nothing() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.click(1, Modifiers::NONE);
    rows.opened();
    let at = rows.at(3);
    rows.harness.down(at, PointerButton::Middle);
    rows.harness.up(at, PointerButton::Middle);
    rows.harness.frame(Vec::new());
    assert_eq!(rows.opened(), [(3, true)]);
    assert_eq!(rows.selected.get_untracked(), [1]);

    rows.key(Key::ArrowDown, Modifiers::NONE);
    rows.key(Key::Enter, Modifiers::CTRL);
    assert_eq!(rows.opened(), [(2, true)]);
    assert_eq!(rows.selected.get_untracked(), [1]);
}
