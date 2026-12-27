use super::*;

/// What a row holds that its item does not say is a new row's as it is handed on: a checkbox nobody
/// hears of, where its scroll was, and what the pointer was over.
#[test]
fn a_row_handed_on_begins_what_is_its_own_anew() {
    let _root = crate::reactive::RootScope::new();
    let mut tree = LongTree::new();
    let shown = (0..).take_while(|key| tree.holds(*key)).count();
    for key in 0..shown - 2 {
        let done = tree.part(key, "done");
        tree.harness.click(done);
        let strip = tree.part(key, "strip");
        tree.harness.scroll(strip, Vec2::new(80.0, 0.0));
    }
    let last = tree.part(shown - 3, "done");
    tree.harness.hover(last);
    tree.harness.settle();
    assert_eq!(told(&tree.harness), (shown - 2, shown - 2), "each is used");
    tree.harness.document_mut().blur();
    tree.harness.leave();

    tree.scroll_to(4000.0);
    assert!(!tree.holds(0));
    assert_eq!(told(&tree.harness), (0, 0), "nothing of that is left");
}

/// How many of the checkboxes are ticked and of the rows' scrolls are not at their start.
fn told(harness: &Harness) -> (usize, usize) {
    let nodes = harness.accessible();
    let ticked = nodes
        .iter()
        .filter(|node| node.toggled() == Some(accesskit::Toggled::True));
    let scrolled = nodes
        .iter()
        .filter(|node| node.scroll_x().unwrap_or(0.0) > 0.0);
    (ticked.count(), scrolled.count())
}
