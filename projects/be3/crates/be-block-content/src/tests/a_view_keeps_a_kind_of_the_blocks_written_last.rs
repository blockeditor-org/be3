use super::*;
use crate::{EditorView, KEPT_BY_BLOCK};

/// What is said of a block that is gone goes once so many others were written since, and leaves
/// nothing behind in what is saved.
#[test]
fn a_view_keeps_a_kind_of_the_blocks_written_last() {
    let mut view = EditorView::document(None);
    keep(&mut view, None, Some(0), 1);
    for number in 0..KEPT_BY_BLOCK {
        keep(&mut view, Some(number), Some(0), number as u64 + 2);
    }
    let late = KEPT_BY_BLOCK as u64 + 2;
    keep(&mut view, Some(0), Some(1), late);
    keep(&mut view, Some(5), None, late + 1);
    assert_eq!(view.root().state.len(), KEPT_BY_BLOCK + 1);
    let full = view.to_bytes().len();

    // The one of which nothing is kept goes first, then the one written first.
    keep(&mut view, Some(KEPT_BY_BLOCK), Some(0), late + 2);
    let of = |view: &EditorViewContent| kept(view).iter().map(|kept| kept.0).collect::<Vec<_>>();
    assert_eq!(of(&view).len(), KEPT_BY_BLOCK);
    keep(&mut view, Some(KEPT_BY_BLOCK + 1), Some(0), late + 3);
    let held = of(&view);
    assert_eq!(held.len(), KEPT_BY_BLOCK);
    assert!(held.contains(&numbered(0)), "it was written again since");
    assert!(!held.contains(&numbered(1)), "the one written longest ago");
    assert!(held.contains(&numbered(2)));
    assert_eq!(
        view.root().view_state(),
        Some(Ok(Sorted(0))),
        "the one of no block is not counted"
    );
    assert!(view.to_bytes().len() <= full + 16);
}
