use super::*;
use crate::database_view::{ColumnRef, SortDirection};

/// What is chosen takes the place of all a view sorts by. Two people choosing at once leaves both,
/// one after the other, which turning the first round keeps and the next choice settles.
#[test]
fn a_view_sorts_by_what_was_chosen_last() {
    let (up, down) = (SortDirection::Ascending, SortDirection::Descending);
    let [ours, theirs, next] =
        [up, down, down].map(|direction| (ColumnRef::from(Uuid::new_v4()), direction));
    let set = |view: &DatabaseViewContent, sort| {
        edited(view, [view.root().set_sort(ObjectId::ROOT, sort)])
    };
    let sorts = |view: &DatabaseViewContent| {
        let sorts = view.root().sorts;
        sorts
            .iter()
            .filter_map(|sort| sort.read())
            .collect::<Vec<_>>()
    };
    let base = DatabaseViewContent::default();

    let (both, conflicts) = merged(&base, &set(&base, Some(ours)), &set(&base, Some(theirs)));
    assert_eq!(conflicts, 0);
    let held = sorts(&both);
    assert_eq!(held.len(), 2);

    let (first, direction) = held[0];
    let turned = (first, if direction == up { down } else { up });
    assert_eq!(sorts(&set(&both, Some(turned))), [turned, held[1]]);

    let chosen = set(&both, Some(next));
    assert_eq!(sorts(&chosen), [next]);
    assert_eq!(sorts(&set(&chosen, None)), []);
}
