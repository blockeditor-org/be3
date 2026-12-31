use super::*;

/// A device kept an edit in doubt twice, a round after another. The commit both sides hold is the
/// first round's: it has that edit, and the order's late copy of it is not replayed on it, though
/// the second round's commit holds it unanswered too.
#[test]
fn an_edit_the_common_commit_holds_is_not_replayed_on_it() {
    let shared = |through| SharedEntries {
        order: ORDER,
        after: Some((0, 1)),
        through: (0, through),
        unanswered: vec![edits(7, 2)],
        to: (0, 4),
    };
    let entries = [
        entry(1, 7, 0),
        entry(2, 7, 1),
        entry(3, 7, 2),
        entry(4, 8, 1),
    ];
    let replayed = |through, held: &[Unanswered]| -> Vec<u64> {
        let replayed = entries.iter();
        let replayed = replayed.filter(|entry| replays(&shared(through), 1, held, entry));
        replayed.map(|entry| entry.sequence).collect()
    };
    assert_eq!(replayed(1, &[]), [1, 2, 3]);
    assert_eq!(replayed(1, &[edits(7, 1)]), [1, 3]);
    assert_eq!(replayed(1, &[edits(8, 1)]), [1, 2, 3], "another origin's");
    // Both sides count the late copy, which each passed over.
    assert_eq!(replayed(2, &[edits(7, 1)]), [1, 3]);
    assert_eq!(replayed(4, &[]), [1, 2, 3, 4]);
}
