use super::*;
use crate::reactive::*;

/// Ctrl+Shift and an arrow move a row into the next list at once. The row, and the live region
/// its carry spoke in, go with the move, so the list it lands in says where it went.
#[test]
fn a_row_moved_into_another_list_by_ctrl_shift_is_announced_where_it_lands() {
    let _root = RootScope::new();
    let state = ReorderLists::new(vec![vec![1, 2], vec![3]]);
    let mut harness = Harness::new(reorder_lists(state));
    harness.settle();
    harness.click(harness.center(harness.find("row.1")));
    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    harness.key(Key::ArrowRight, ctrl_shift);
    harness.frame(Vec::new());
    assert_eq!(state.list(0), vec![2]);
    assert_eq!(state.list(1), vec![1, 3]);
    let said: Vec<String> = harness
        .accessible()
        .into_iter()
        .filter(|node| node.role() == accesskit::Role::Status)
        .filter_map(|node| node.label().map(str::to_owned))
        .collect();
    assert_eq!(said, ["Row 1 moved to position 1 of 2"]);
}
