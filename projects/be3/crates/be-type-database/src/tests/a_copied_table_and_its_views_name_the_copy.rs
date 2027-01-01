use super::*;
use crate::database::RowRef;
use crate::database_view::{
    ColumnTotal, ColumnWidth, FilterCondition, SortDirection, ViewFilter, Wanted,
};
use crate::formula::{ColumnWritten, FormulaColumn, FormulaRows};

#[test]
fn a_copied_table_and_its_views_name_the_copy() {
    let [original, copy, row] = [1, 2, 3].map(Uuid::from_u128);
    let (parent, add_parent) = Database::add_field("Parent", DatabaseFieldType::Relation);
    let (asked_of, add_own) =
        DatabaseView::add_filter(Database::VIEW_ID, parent.into(), FilterCondition::AnyOf, []);
    let (worked_out, add_worked_out) = Database::add_field("Worked out", DatabaseFieldType::String);
    let (held, add_held) = Database::add_row(Made::default(), [] as [(Uuid, DatabaseValue); 0]);
    let formula = |database| Formula {
        pieces: vec![FormulaPiece::Column(FormulaColumn {
            table: None,
            column: ColumnRef::inverse(database, parent),
            rows: FormulaRows::This,
            written: ColumnWritten::Name,
        })],
        ..Formula::default()
    };
    let own = |database| {
        let children = Some(ColumnRef::inverse(database, parent));
        let wanted = Wanted::Row(RowRef { database, row });
        let cell = DatabaseValue::Formula(formula(database));
        [
            SchemaField::set_links_to(parent, Some(database)),
            SchemaField::set_formula(worked_out, Some(formula(database))),
            Database::set_value(held, worked_out, Some(&cell)),
            DatabaseView::set_group_by(Database::VIEW_ID, children),
            ViewFilter::add_value(asked_of, wanted),
        ]
    };
    let empty = edited(
        &DatabaseContent::default(),
        [add_parent, add_worked_out, add_held, add_own],
    );
    let table = edited(&empty, own(original));
    let blank = DatabaseViewContent::default();
    let (filter, add_filter) =
        DatabaseView::add_filter(ObjectId::ROOT, parent.into(), FilterCondition::AnyOf, []);
    let named = |content: &DatabaseViewContent, database| {
        let children = ColumnRef::inverse(database, parent);
        let wide = ColumnWidth {
            column: children,
            width: 240.0,
            rest: Default::default(),
        };
        let total = ColumnTotal {
            column: children,
            function: "COUNT".to_owned(),
            rest: Default::default(),
        };
        edited(
            content,
            [
                DatabaseView::set_database(database),
                DatabaseView::set_group_by(ObjectId::ROOT, Some(children)),
                DatabaseView::set_calendar_end(ObjectId::ROOT, Some(children)),
                content.root().set_hidden(ObjectId::ROOT, children, true),
                DatabaseView::WIDTHS
                    .put(ObjectId::ROOT, &children.id(), Some(&wide))
                    .into(),
                DatabaseView::TOTALS
                    .put(ObjectId::ROOT, &children.id(), Some(&total))
                    .into(),
                ViewFilter::add_value(filter, Wanted::Row(RowRef { database, row })),
                content
                    .root()
                    .set_sort(ObjectId::ROOT, Some((children, SortDirection::Ascending))),
            ],
        )
    };
    let view = named(&edited(&blank, [add_filter]), original);
    let copied = ChildChange::Replace {
        old: original,
        new: copy,
    };

    let edit = Database::child_edit(&table, copied, 0);
    let table = edited(&table, edit).root();
    let shown = &table.view.get(Database::VIEW_ID).unwrap().value;
    assert_eq!(table.fields()[0].relation_options.database, Some(copy));
    assert_eq!(shown.group_by, Some(ColumnRef::inverse(copy, parent)));
    assert_eq!(table.fields()[1].formula, Some(formula(copy)));
    let cell = table.rows[0].value(worked_out);
    assert_eq!(cell, Some(&DatabaseValue::Formula(formula(copy))));
    let link = Wanted::Row(RowRef {
        database: copy,
        row,
    });
    assert_eq!(shown.filters[0].values[0].wanted, Some(link));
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
    let shown = |hidden: &be_block_model::Map<Uuid, ColumnRef>| {
        hidden.values().copied().collect::<Vec<_>>()
    };
    assert_eq!(shown(&view_copy.hidden), [children]);
    let widths = view_copy.widths.values();
    let widths: Vec<_> = widths.map(|held| (held.column, held.width)).collect();
    assert_eq!(widths, [(children, 240.0)]);
    let totals = view_copy.totals.values().map(|held| held.column);
    assert_eq!(totals.collect::<Vec<_>>(), [children]);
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
    let hide = view_copy.set_hidden(ObjectId::ROOT, ColumnRef::inverse(original, parent), true);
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
    let (own, add_own) = DatabaseView::add_filter(
        ObjectId::ROOT,
        parent.into(),
        FilterCondition::AnyOf,
        [Wanted::Row(asked)],
    );
    let (inverse, add_inverse) = DatabaseView::add_filter(
        ObjectId::ROOT,
        linked,
        FilterCondition::AnyOf,
        [Wanted::Row(asked)],
    );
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
