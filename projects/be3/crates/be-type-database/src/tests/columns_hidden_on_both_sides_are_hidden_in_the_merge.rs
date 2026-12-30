use super::*;
use crate::database_view::ColumnRef;

/// Two people each hide a column of a view offline, one of them a column shown the other way round,
/// and one shows another again: the merge holds all three.
#[test]
fn columns_hidden_on_both_sides_are_hidden_in_the_merge() {
    let source = Uuid::new_v4();
    let [shown, ours, theirs] = [(); 3].map(|()| ColumnRef::from(Uuid::new_v4()));
    let inverse = ColumnRef::inverse(source, theirs.field);
    let hide = |column| DatabaseView::set_hidden(column, true);
    let base = edited(&DatabaseViewContent::default(), [hide(shown)]);

    let (merged, conflicts) = merged(
        &base,
        &edited(&base, [hide(ours), DatabaseView::set_hidden(shown, false)]),
        &edited(&base, [hide(inverse)]),
    );

    assert_eq!(conflicts, 0);
    let hidden = merged.root().hidden;
    let mut wanted = vec![(ours, true), (inverse, true)];
    wanted.sort();
    let held: Vec<_> = hidden
        .iter()
        .map(|(column, held)| (*column, *held))
        .collect();
    assert_eq!(held, wanted);
    assert_eq!(BlockContent::references(&merged), [source]);
}
