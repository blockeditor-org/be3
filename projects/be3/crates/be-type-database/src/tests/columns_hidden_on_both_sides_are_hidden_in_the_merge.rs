use super::*;
use crate::database_view::ColumnRef;

/// Two people each hide a column of a view offline, one of them a column shown the other way round,
/// and one shows another again: the merge holds all three.
#[test]
fn columns_hidden_on_both_sides_are_hidden_in_the_merge() {
    let source = Uuid::new_v4();
    let [shown, ours, theirs] = [(); 3].map(|()| ColumnRef::from(Uuid::new_v4()));
    let inverse = ColumnRef::inverse(source, theirs.id());
    let hide = |column| DatabaseView::default().set_hidden(ObjectId::ROOT, column, true);
    let base = edited(&DatabaseViewContent::default(), [hide(shown)]);

    let (merged, conflicts) = merged(
        &base,
        &edited(
            &base,
            [
                hide(ours),
                base.root().set_hidden(ObjectId::ROOT, shown, false),
            ],
        ),
        &edited(&base, [hide(inverse)]),
    );

    assert_eq!(conflicts, 0);
    let hidden = merged.root().hidden;
    assert_eq!(hidden.len(), 2);
    assert!(
        [ours, inverse]
            .iter()
            .all(|column| hidden.get(&column.id()) == Some(column))
    );
    assert_eq!(BlockContent::references(&merged), [source]);
}
