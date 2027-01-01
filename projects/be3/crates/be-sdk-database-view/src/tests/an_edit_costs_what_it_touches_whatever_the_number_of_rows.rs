use super::*;
use crate::groups::PLACED;
use be_type_database::database_view::FilterCondition;
use be_type_database::formula::{ColumnWritten, Formula, FormulaColumn, FormulaPiece, FormulaRows};

const EDITS: [&str; 6] = ["letter", "sorted", "hidden", "grouped", "added", "deleted"];

/// How many rows' places each of `EDITS` works out in a view of `count` rows, sorted by what a
/// formula comes to, filtered and grouped, of a database whose rows link to each other.
fn costs(kind: DatabaseViewKind, count: usize) -> Vec<usize> {
    let (mut harness, fields) = table(&[
        ("Name", DatabaseFieldType::String),
        ("Rank", DatabaseFieldType::Number),
        ("Status", DatabaseFieldType::Enum),
        ("Blocks", DatabaseFieldType::Relation),
        ("Order", DatabaseFieldType::Number),
    ]);
    let [name, rank, status, blocks, order] = fields[..] else {
        unreachable!("five fields were made")
    };
    let states = ["To do", "Done"].map(|name| {
        let (id, edit) = SchemaField::add_option(status, name);
        harness.edit::<DatabaseContent>(None, &edit);
        id
    });
    let mut rows = Vec::new();
    let mut edit = Edit::default();
    edit.0
        .extend(SchemaField::set_links_to(blocks, Some(TABLE)).0);
    edit.0.extend(SchemaField::set_multiple(blocks, true).0);
    edit.0
        .extend(SchemaField::set_inverse(blocks, "Blocked by").0);
    for index in 0..count {
        let (row, added) = Database::add_row(
            Made::default(),
            vec![
                (name, DatabaseValue::String(format!("Row {index}"))),
                (rank, DatabaseValue::Number(index as f64)),
                (status, DatabaseValue::Enum(states[index % 2])),
            ],
        );
        rows.push(row);
        edit.0.extend(added.0);
    }
    let link = RowRef {
        database: TABLE,
        row: rows[1].as_uuid(),
    };
    edit.0.extend(Database::link(rows[0], blocks, link).0);
    harness.edit::<DatabaseContent>(None, &edit);
    let read = FormulaColumn {
        table: None,
        column: rank.into(),
        rows: FormulaRows::This,
        written: ColumnWritten::Name,
    };
    let twice = Formula {
        pieces: vec![
            FormulaPiece::Column(read),
            FormulaPiece::Text("*2".to_owned()),
        ],
        ..Formula::default()
    };
    harness.edit::<DatabaseContent>(None, &SchemaField::set_formula(order, Some(twice)));
    let sort = Some((order.into(), SortDirection::Ascending));
    for edit in [
        DatabaseView::default().set_sort(Database::VIEW_ID, sort),
        DatabaseView::set_group_by(Database::VIEW_ID, Some(status.into())),
        DatabaseView::add_filter(
            Database::VIEW_ID,
            name.into(),
            FilterCondition::Contains,
            [Wanted::Value(DatabaseValue::String("Row".into()))],
        )
        .1,
        DatabaseView::set_kind(Database::VIEW_ID, kind),
    ] {
        harness.edit::<DatabaseContent>(None, &edit);
    }
    harness.run();

    let named = |text: &str| DatabaseValue::String(text.into());
    let edits = [
        Database::set_value(rows[0], name, Some(&named("Row 0a"))),
        Database::set_value(rows[0], rank, Some(&DatabaseValue::Number(4.5))),
        Database::set_value(rows[2], name, Some(&named("Hidden"))),
        Database::set_value(rows[4], status, Some(&DatabaseValue::Enum(states[1]))),
        Database::add_row(
            Made::default(),
            vec![(name, named("Row new")), (rank, DatabaseValue::Number(2.5))],
        )
        .1,
        Database::remove_row(rows[6]),
    ];
    // Once for what a first change sets up.
    let first = Database::set_value(rows[0], name, Some(&named("Row 0")));
    harness.edit::<DatabaseContent>(None, &first);
    edits
        .iter()
        .map(|edit| {
            let store = harness.store();
            store.edit::<DatabaseContent>(Some(TABLE), edit);
            let before = PLACED.get();
            harness.run();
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
