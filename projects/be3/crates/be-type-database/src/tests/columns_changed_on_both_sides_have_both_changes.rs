use super::*;
use crate::database_view::ViewColumn;

/// Two people change how a table's own view shows its columns, apart or at once: one hides a column
/// nobody had changed that the other widens, each hides one more, and one shows another again. All of
/// it stays.
#[test]
fn columns_changed_on_both_sides_have_both_changes() {
    let source = Uuid::new_v4();
    let [shown, ours, both] = [(); 3].map(|()| ColumnRef::from(Uuid::new_v4()));
    let inverse = ColumnRef::inverse(source, both.id());
    let at = Database::VIEW_ID;
    let hide = |column| DatabaseView::default().set_hidden(at, column, true);
    let base = edited(&DatabaseContent::default(), [hide(shown)]);
    let view = |table: &DatabaseContent| table.read::<DatabaseView>(at).unwrap();
    let showing = view(&base).set_hidden(at, shown, false);
    let widening = DatabaseView::default()
        .change_column(at, both, |held| ViewColumn::WIDTH.set(held, &Some(240.0)));

    let mine = [hide(ours), showing, hide(both)];
    let theirs = [hide(inverse), widening];
    let (merged, conflicts) = merged(
        &base,
        &edited(&base, mine.clone()),
        &edited(&base, theirs.clone()),
    );
    assert_eq!(conflicts, 0);
    let live = edited(&edited(&base, mine), theirs);

    for table in [merged, live] {
        let view = view(&table);
        let mut hidden = hidden(&view);
        hidden.sort_by_key(|column| column.id());
        let mut wanted = [ours, both, inverse];
        wanted.sort_by_key(|column| column.id());
        assert_eq!(hidden, wanted);
        let columns = view.columns.iter();
        let columns: Vec<_> = columns
            .filter(|held| held.column == Some(both))
            .map(|held| held.width)
            .collect();
        assert_eq!(columns, [Some(240.0)]);
        assert_eq!(BlockContent::references(&table), [source]);
    }
}
