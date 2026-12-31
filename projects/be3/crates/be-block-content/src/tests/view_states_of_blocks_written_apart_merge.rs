use super::*;
use crate::EditorView;

/// Two devices write of their own and of one block with no word of each other, the one's first
/// writes: each block's last write stays, and a removal is a write as any.
#[test]
fn view_states_of_blocks_written_apart_merge() {
    let base = EditorView::document(None);
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    keep(&mut ours, Some(1), Some(10), 1);
    keep(&mut ours, Some(3), Some(30), 5);
    keep(&mut theirs, Some(2), Some(20), 2);
    keep(&mut theirs, Some(3), Some(31), 4);
    keep(&mut theirs, None, Some(7), 3);
    for (ours, theirs) in [(&ours, &theirs), (&theirs, &ours)] {
        let (mut merged, conflicts) = EditorViewContent::merge(&base, ours, theirs);
        assert_eq!(conflicts, 0);
        assert_eq!(
            kept(&merged),
            [(numbered(1), 10), (numbered(2), 20), (numbered(3), 30)]
        );
        assert_eq!(merged.root().view_state(None), Some(Ok(Sorted(7))));
        keep(&mut merged, Some(3), None, 6);
        assert_eq!(kept(&merged), [(numbered(1), 10), (numbered(2), 20)]);
    }
}
