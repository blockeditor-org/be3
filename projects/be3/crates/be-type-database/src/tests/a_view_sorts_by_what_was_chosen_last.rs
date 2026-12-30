use super::*;
use crate::database_view::{DatabaseViewSort, SortDirection};

/// What is chosen takes the place of all a view sorts by. Two people choosing at once leaves both,
/// one after the other, which the next choice settles.
#[test]
fn a_view_sorts_by_what_was_chosen_last() {
    let by = |direction| DatabaseViewSort {
        column: Uuid::new_v4().into(),
        direction,
    };
    let [ours, theirs, next] = [
        by(SortDirection::Ascending),
        by(SortDirection::Descending),
        by(SortDirection::Descending),
    ];
    let set = |view: &DatabaseViewContent, sort| edited(view, [DatabaseView::set_sort(view, sort)]);
    let sorts = |view: &DatabaseViewContent| {
        let sorts = view.root().sorts;
        sorts.iter().map(|sort| sort.value).collect::<Vec<_>>()
    };
    let base = DatabaseViewContent::default();

    let (both, conflicts) = merged(&base, &set(&base, Some(ours)), &set(&base, Some(theirs)));
    assert_eq!(conflicts, 0);
    assert_eq!(sorts(&both).len(), 2);

    let chosen = set(&both, Some(next));
    assert_eq!(sorts(&chosen), [next]);
    assert_eq!(sorts(&set(&chosen, None)), []);
}
