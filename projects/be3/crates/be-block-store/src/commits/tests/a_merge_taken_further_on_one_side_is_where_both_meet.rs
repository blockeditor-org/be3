use super::*;

/// One merge of a head takes in an edit, another of the same head a later one made on that: the
/// second holds all of the first, which is what both hold, rather than the head under them.
#[test]
fn a_merge_taken_further_on_one_side_is_where_both_meet() {
    let store = store();
    let base = commit(&store, "base\n", 1_000, None);
    let head = sealed(&store, 2, &[base]);
    let edit = commit(&store, "edit\n", 1_500, Some(base));
    let later = commit(&store, "edit\nlater\n", 2_000, Some(edit));
    let first = merged(&store, &[head, edit]);
    let second = merged(&store, &[head, later]);
    for (ours, theirs) in [(first, second), (second, first)] {
        assert_eq!(
            store.common_ancestor(ours, theirs, None).unwrap(),
            MergeBase::Base(first)
        );
    }
}
