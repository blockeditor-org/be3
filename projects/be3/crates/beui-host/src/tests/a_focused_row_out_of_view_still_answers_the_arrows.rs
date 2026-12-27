use super::*;

/// The focus in a row out of view goes on answering the keys, and brings the next row into view.
#[test]
fn a_focused_row_out_of_view_still_answers_the_arrows() {
    let _root = crate::reactive::RootScope::new();
    let mut tree = LongTree::new();
    let at = tree.part(1, "row");
    tree.harness.click(at);
    tree.scroll_to(FAR);
    assert!(!tree.holds(2));
    tree.harness.key(Key::ArrowDown, Modifiers::NONE);
    tree.harness.settle();
    assert!(tree.holds(2) && tree.holds(3), "the next is shown");
    let view = tree
        .harness
        .document()
        .accessibility_view()
        .expect("it is described");
    let focused = view.focus().and_then(|id| view.get(&id));
    assert_eq!(focused.and_then(|node| node.label()), Some("row 2"));
}
