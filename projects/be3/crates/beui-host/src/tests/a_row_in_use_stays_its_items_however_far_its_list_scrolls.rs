use super::*;

const FAR: f32 = 6000.0;

/// Whatever a person has begun in a row goes on in it, out of view too, and the row goes to another
/// item only once that is over.
#[test]
fn a_row_in_use_stays_its_items_however_far_its_list_scrolls() {
    let _root = crate::reactive::RootScope::new();
    for (what, begin, end) in USES {
        let mut tree = LongTree::new();
        begin(&mut tree);
        for far in [FAR, FAR * 1.5, FAR] {
            tree.scroll_to(far);
            assert!(tree.holds(1), "a row with {what} is held");
        }
        assert!(!tree.holds(2), "the rows beside it are not");
        end(&mut tree);
        tree.harness.settle();
        for far in [FAR * 1.5, FAR] {
            tree.scroll_to(far);
        }
        assert!(!tree.holds(1), "a row with {what} over is let go");
    }
}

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

type Use = fn(&mut LongTree);

const USES: [(&str, Use, Use); 7] = [
    (
        "a press",
        |tree| {
            let at = tree.part(1, "row");
            tree.harness.down(at, PointerButton::Primary);
        },
        |tree| {
            tree.harness.up(pos2(500.0, 300.0), PointerButton::Primary);
            leave_focus(tree);
        },
    ),
    (
        "a drag begun",
        |tree| {
            let at = tree.part(1, "row");
            tree.harness.down(at, PointerButton::Primary);
            tree.harness.hover(at + Vec2::new(0.0, 20.0));
        },
        |tree| {
            tree.harness.up(pos2(500.0, 300.0), PointerButton::Primary);
            leave_focus(tree);
        },
    ),
    (
        "a popover open",
        |tree| {
            let at = tree.part(1, "card");
            tree.harness.click(at);
            tree.harness.settle();
        },
        |tree| {
            tree.harness.key(Key::Escape, Modifiers::NONE);
            leave_focus(tree);
        },
    ),
    (
        "its menu open",
        |tree| {
            let at = tree.part(1, "row");
            tree.harness.click_with(at, PointerButton::Secondary);
            tree.harness.settle();
        },
        |tree| {
            tree.harness.key(Key::Escape, Modifiers::NONE);
            leave_focus(tree);
        },
    ),
    (
        "the focus",
        |tree| {
            let at = tree.part(1, "row");
            tree.harness.click(at);
        },
        leave_focus,
    ),
    (
        "its name being edited",
        |tree| {
            tree.editing.set(Some(1));
            tree.harness.settle();
            tree.harness.type_text("another");
        },
        |tree| {
            tree.harness.key(Key::Enter, Modifiers::NONE);
            assert_eq!(tree.editing.get_untracked(), None);
            leave_focus(tree);
        },
    ),
    (
        "text selected",
        |tree| {
            let at = tree.part(1, "text");
            tree.harness.double_click(at);
            leave_focus(tree);
        },
        |tree| {
            tree.scroll_to(0.0);
            let at = tree.part(1, "text");
            tree.harness.advance(Duration::from_secs(2));
            tree.harness.click(at);
            leave_focus(tree);
        },
    ),
];

fn leave_focus(tree: &mut LongTree) {
    tree.harness.document_mut().blur();
    tree.harness.frame(Vec::new());
}
