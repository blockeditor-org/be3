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
    let show = view_copy.set_hidden(children, false);
    let shown = edited(&edited(&view, edit), [show]).root();
    assert!(shown.hidden.is_empty());
    let link = RowRef {
        database: copy,
        row,
    };
    assert_eq!(*wanted, Some(Wanted::Row(link)));
}
