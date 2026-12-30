use super::*;
use crate::database::RowRef;
use crate::database_view::{ColumnRef, FilterCondition, SortDirection, ViewFilter, Wanted};

/// Each names the original throughout; where that is gone, what named it goes.
#[test]
fn a_copied_database_s_schema_and_view_name_the_copy() {
    let [original, copy, row, page] = [1, 2, 3, 4].map(Uuid::from_u128);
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
                DatabaseView::set_hidden(children, true),
                ViewFilter::add_value(filter, Wanted::Row(RowRef { database, row })),
                content
                    .root()
                    .set_sort(Some((children, SortDirection::Ascending))),
            ],
        )
    };
    let view = named(&edited(&blank, [add_filter]), original);
    let schema = schema_of(original);
    let old = original;
    let changed = |change| {
        (
            edited(&schema, DatabaseSchema::child_edit(&schema, change, 0)),
            edited(&view, DatabaseView::child_edit(&view, change, 0)).root(),
        )
    };

    let (schema_copy, view_copy) = changed(ChildChange::Replace { old, new: copy });
    assert!(schema_copy == schema_of(copy));
    let children = ColumnRef::inverse(copy, parent);
    assert_eq!(view_copy.database, Some(copy.into()));
    assert_eq!(view_copy.group_by, Some(children));
    assert_eq!(view_copy.calendar_end, Some(children));
    assert_eq!(
        view_copy.sorts.iter().next().unwrap().column,
        Some(children)
    );
    assert!(view_copy.hidden.iter().eq([(&children.id(), &children)]));
    let filters = view_copy.filters;
    let wanted = &filters
        .iter()
        .next()
        .unwrap()
        .values
        .iter()
        .next()
        .unwrap()
        .wanted;
    let link = RowRef {
        database: copy,
        row,
    };
    assert_eq!(*wanted, Some(Wanted::Row(link)));

    let (schema_gone, view_gone) = changed(ChildChange::Delete(old));
    assert_eq!(
        schema_gone.root().fields()[0].relation_options.database,
        None
    );
    assert_eq!(view_gone, DatabaseView::default());
    let (_, same) = changed(ChildChange::Delete(page));
    assert_eq!(same, view.root());
}
