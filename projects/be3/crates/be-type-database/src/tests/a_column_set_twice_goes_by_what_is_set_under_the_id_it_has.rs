use super::*;
use crate::database_view::{ColumnRef, ColumnWidth};

/// A copy keeps what was set of a column under the id the column had, so one set again in the copy
/// has two entries, until it is set once more.
#[test]
fn a_column_set_twice_goes_by_what_is_set_under_the_id_it_has() {
    let own = Uuid::from_u128(2);
    let column = ColumnRef::from(own);
    for old in [1, 3].map(Uuid::from_u128) {
        let width = |key, width| {
            let set = ColumnWidth {
                column,
                width,
                rest: Default::default(),
            };
            DatabaseView::WIDTHS
                .put(ObjectId::ROOT, &key, Some(&set))
                .into()
        };
        let hidden = |key| {
            let field = DatabaseView::HIDDEN;
            field.put(ObjectId::ROOT, &key, Some(&column)).into()
        };
        let view = edited(
            &DatabaseViewContent::default(),
            [
                width(own, 240.0),
                width(old, 80.0),
                hidden(own),
                hidden(old),
            ],
        );
        let root = view.root();
        let widths = DatabaseView::of_columns(&root.widths);
        let widths: Vec<_> = widths.iter().map(|(at, held)| (*at, held.width)).collect();
        assert_eq!(widths, [(own, 240.0)]);

        let set = |hidden| edited(&view, [root.set_hidden(ObjectId::ROOT, column, hidden)]);
        let left = |view: DatabaseViewContent| {
            view.root()
                .hidden
                .iter()
                .map(|(at, _)| *at)
                .collect::<Vec<_>>()
        };
        assert_eq!(left(set(true)), [own]);
        assert!(left(set(false)).is_empty());
    }
}
