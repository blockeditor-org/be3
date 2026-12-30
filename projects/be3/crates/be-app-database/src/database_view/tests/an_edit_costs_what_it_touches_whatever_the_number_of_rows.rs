use super::*;
use crate::database_view::groups::PLACED;
use be_type_database::database_view::{DatabaseViewSort, FilterCondition, SortDirection};

const EDITS: [&str; 6] = ["letter", "sorted", "hidden", "grouped", "added", "deleted"];

/// How many rows' places each of `EDITS` works out in a view of `count` rows, sorted, filtered and
/// grouped, of a database whose rows link to each other.
fn costs(kind: DatabaseViewKind, count: usize) -> Vec<usize> {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Rank", DatabaseFieldType::Number),
        ("Status", DatabaseFieldType::Enum),
        ("Blocks", DatabaseFieldType::Relation),
    ]);
    let [name, rank, status, blocks] = fixture.fields[..] else {
        unreachable!("four fields were made")
    };
    let states = [
        fixture.option(status, "To do"),
        fixture.option(status, "Done"),
    ];
    let database = fixture.database;
    let related = DatabaseRelationOptions {
        database: Some(database),
        multiple: true,
        inverse: "Blocked by".into(),
    };
    fixture.harness.edit::<DatabaseSchemaContent>(
        Some(fixture.schema),
        &DatabaseSchema::set_relation_options(blocks, related),
    );
    let mut rows = Vec::new();
    let mut edit = Edit::default();
    for index in 0..count {
        let (row, added) = Database::add_row(vec![
            (name, DatabaseValue::String(format!("Row {index}"))),
            (rank, DatabaseValue::Number(index as f64)),
            (status, DatabaseValue::Enum(states[index % 2])),
        ]);
        rows.push(row);
        edit.0.extend(added.0);
    }
    let link = RowRef {
        database,
        row: rows[1].as_uuid(),
    };
    edit.0.extend(Database::link(rows[0], blocks, link).0);
    fixture
        .harness
        .edit::<DatabaseContent>(Some(database), &edit);
    for edit in [
        DatabaseView::set_sort(Some(DatabaseViewSort {
            column: rank.into(),
            direction: SortDirection::Ascending,
        })),
        DatabaseView::set_group_by(Some(status.into())),
        DatabaseView::add_filter(Some(name.into()), FilterCondition::Contains("Row".into())).1,
        DatabaseView::set_kind(kind),
    ] {
        fixture.edit_view(edit);
    }
    fixture.settle();

    let named = |text: &str| DatabaseValue::String(text.into());
    let edits = [
        Database::set_value(rows[0], name, Some(&named("Row 0a"))),
        Database::set_value(rows[0], rank, Some(&DatabaseValue::Number(4.5))),
        Database::set_value(rows[2], name, Some(&named("Hidden"))),
        Database::set_value(rows[4], status, Some(&DatabaseValue::Enum(states[1]))),
        Database::add_row(vec![
            (name, named("Row new")),
            (rank, DatabaseValue::Number(2.5)),
        ])
        .1,
        Database::remove_row(rows[6]),
    ];
    // Once for what a first change sets up.
    let first = Database::set_value(rows[0], name, Some(&named("Row 0")));
    fixture
        .harness
        .edit::<DatabaseContent>(Some(database), &first);
    edits
        .iter()
        .map(|edit| {
            let store = fixture.harness.store();
            store.edit::<DatabaseContent>(Some(database), edit);
            let before = PLACED.get();
            fixture.settle();
            PLACED.get() - before
        })
        .collect()
}

#[test]
fn an_edit_costs_what_it_touches_whatever_the_number_of_rows() {
    for kind in [
        DatabaseViewKind::Spreadsheet,
        DatabaseViewKind::List,
        DatabaseViewKind::Kanban,
    ] {
        let (few, many) = (costs(kind, 100), costs(kind, 1_600));
        for ((edit, few), many) in EDITS.into_iter().zip(few).zip(many) {
            assert_eq!(few, many, "{kind:?}, {edit}");
        }
    }
}
