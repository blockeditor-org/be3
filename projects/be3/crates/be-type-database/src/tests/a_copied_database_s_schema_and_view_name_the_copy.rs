use super::*;
use crate::database::RowRef;
use crate::database_view::{ColumnRef, FilterCondition, SortDirection, ViewFilter, Wanted};

#[test]
fn a_copied_database_s_schema_and_view_name_the_copy() {
    let [original, copy, row] = [1, 2, 3].map(Uuid::from_u128);
    let (parent, add_parent) = DatabaseSchema::add_field("Parent", DatabaseFieldType::Relation);
    let schema_of = |database| {
        edited(
            &DatabaseSchemaContent::default(),
            [
                add_parent.clone(),
                DatabaseSchema::set_links_to(parent, Some(database)),
            ],
        )
    };
    let blank = DatabaseViewContent::default();
    let (filter, add_filter) = DatabaseView::add_filter(parent.into(), FilterCondition::AnyOf, []);
    let named = |content: &DatabaseViewContent, database| {
        let children = ColumnRef::inverse(database, parent);
        edited(
            content,
            [
                DatabaseView::set_database(database),
                DatabaseView::set_group_by(Some(children)),
                DatabaseView::set_calendar_end(Some(children)),
                content.root().set_hidden(children, true),
                ViewFilter::add_value(filter, Wanted::Row(RowRef { database, row })),
                content
                    .root()
                    .set_sort(Some((children, SortDirection::Ascending))),
            ],
        )
    };
    let view = named(&edited(&blank, [add_filter]), original);
    let schema = schema_of(original);
    let copied = ChildChange::Replace {
        old: original,
        new: copy,
    };

    let edit = DatabaseSchema::child_edit(&schema, copied, 0);
    assert!(edited(&schema, edit) == schema_of(copy));
    let edit = DatabaseView::child_edit(&view, copied, 0);
    let view_copy = edited(&view, edit.clone()).root();
    let children = ColumnRef::inverse(copy, parent);
    assert_eq!(view_copy.database, Some(copy.into()));
    assert_eq!(view_copy.group_by, Some(children));
    assert_eq!(view_copy.calendar_end, Some(children));
    assert_eq!(
        view_copy.sorts.iter().next().unwrap().column,
        Some(children)
    );
    assert!(view_copy.hidden.values().eq([&children]));
    let filters = &view_copy.filters;
    let wanted = &filters
        .iter()
        .next()
        .unwrap()
        .values
        .iter()
        .next()
        .unwrap()
        .wanted;
    // The original's is another column, hidden beside it.
    let hide = view_copy.set_hidden(ColumnRef::inverse(original, parent), true);
    let both = edited(&edited(&view, edit), [hide]).root();
    assert_eq!(both.hidden.len(), 2);
    let link = RowRef {
        database: copy,
        row,
    };
    assert_eq!(*wanted, Some(Wanted::Row(link)));

    // Where it is another database the view's rows link to, they link to the original still: only
    // the column it shows of it is the copy's, with the rows asked for in it.
    let other = Uuid::from_u128(4);
    let linked = ColumnRef::inverse(original, parent);
    let asked = RowRef {
        database: original,
        row,
    };
    let (own, add_own) =
        DatabaseView::add_filter(parent.into(), FilterCondition::AnyOf, [Wanted::Row(asked)]);
    let (inverse, add_inverse) =
        DatabaseView::add_filter(linked, FilterCondition::AnyOf, [Wanted::Row(asked)]);
    let view = edited(
        &blank,
        [DatabaseView::set_database(other), add_own, add_inverse],
    );
    let view = edited(&view, DatabaseView::child_edit(&view, copied, 0)).root();
    let asks = |filter| {
        let values = &view.filters.get(filter).unwrap().values;
        values.iter().next().unwrap().wanted.clone()
    };
    assert_eq!(view.database, Some(other.into()));
    assert_eq!(asks(own), Some(Wanted::Row(asked)));
    assert_eq!(asks(inverse), Some(Wanted::Row(link)));
}
