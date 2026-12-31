use be_block_content::Undo;

use super::*;
use crate::database_view::ColumnWidth;

/// Two people change how a table's own view shows its columns, apart or at once: one hides a column
/// that the other widens, each hides one more, and one shows another again. All of it stays, and
/// undoing what one did takes nothing of the other's.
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
    let wide = ColumnWidth {
        column: both,
        width: 240.0,
        rest: Default::default(),
    };
    let widening = DatabaseView::WIDTHS.put(at, &both.id(), Some(&wide));

    let mine = [hide(ours), showing, hide(both)];
    let theirs = [hide(inverse), widening.into()];
    let (merged, conflicts) = merged(
        &base,
        &edited(&base, mine.clone()),
        &edited(&base, theirs.clone()),
    );
    assert_eq!(conflicts, 0);
    let live = edited(&edited(&base, mine), theirs.clone());

    let holds = |table: &DatabaseContent, wanted: &[ColumnRef]| {
        let view = view(table);
        let wanted = wanted.iter().map(|column| (column.id(), *column));
        assert_eq!(view.hidden, wanted.collect());
        assert_eq!(
            view.widths,
            [(both.id(), wide.clone())].into_iter().collect()
        );
        assert_eq!(BlockContent::references(table), [source]);
    };
    for table in [merged, live] {
        holds(&table, &[ours, both, inverse]);
    }

    let step = base.step(&hide(both)).expect("it changes the view");
    let table = edited(&edited(&base, [hide(both)]), theirs);
    holds(&edited(&table, table.revert(&step)), &[shown, inverse]);
}
