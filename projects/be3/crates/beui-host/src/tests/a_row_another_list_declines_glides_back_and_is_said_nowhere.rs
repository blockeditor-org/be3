use super::*;
use crate::reactive::*;

/// A row moved into a list whose app leaves it out did not move: it goes back to its own list,
/// and neither list says it moved.
#[test]
fn a_row_another_list_declines_glides_back_and_is_said_nowhere() {
    let _root = RootScope::new();
    let state = ReorderLists {
        declines: Some(1),
        ..ReorderLists::new(vec![vec![1, 2], vec![3]])
    };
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
    assert_eq!(
        state.moves.with_untracked(|moves| moves.len()),
        1,
        "the list it was dropped on heard the drop"
    );
    assert_eq!(state.list(0), vec![1, 2]);
    assert_eq!(state.list(1), vec![3]);
    let moved: Vec<String> = harness
        .accessible()
        .into_iter()
        .filter(|node| node.role() == accesskit::Role::Status)
        .filter_map(|node| node.label().map(str::to_owned))
        .filter(|said| said.contains("moved"))
        .collect();
    assert!(moved.is_empty(), "nothing says it moved: {moved:?}");
}
