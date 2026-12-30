use be_block_model::{BlockRef, Document, List, Map, Model};
use be_type_database::database_view::{FilterCondition, ViewFilter};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerDatabase {
    schema: Option<BlockRef>,
    prefix: String,
    rows: List<NewerRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerRow {
    values: Map<Uuid, NewerValue>,
}

/// As `DatabaseValue`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerValue {
    String(String),
    Number(f64),
    Enum(Uuid),
    Block(Uuid),
    Boolean(bool),
    Color(u32),
    Datetime(i64),
    Relation(u32),
    Links(u32),
    Date(i64),
    LocalDateTime(i64),
    Duration(u32),
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerSchema {
    fields: List<NewerField>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerField {
    name: String,
    field_type: NewerFieldType,
}

/// As `DatabaseFieldType`, with one more.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerFieldType {
    #[default]
    #[schema(default)]
    String,
    Number,
    Enum,
    Block,
    Boolean,
    Color,
    Datetime,
    Relation,
    Date,
    LocalDateTime,
    Formula,
}

/// What a newer version put in a cell, and a field of a type only it knows, are shown as such in
/// the table and in the row's own pane, where neither can be written over; and the rest of the row
/// is edited as ever.
#[test]
fn a_cell_or_field_of_a_newer_version_says_so_and_takes_no_edit() {
    let [name, spent, total, done] = [1, 2, 3, 4].map(Uuid::from_u128);
    let field = |id, name: &str, field_type| {
        let name = name.to_owned();
        (ObjectId::from_uuid(id), NewerField { name, field_type })
    };
    let schema = Document::new(&NewerSchema {
        fields: List::with_ids([
            field(name, "Name", NewerFieldType::String),
            field(spent, "Spent", NewerFieldType::Number),
            field(total, "Total", NewerFieldType::Formula),
            field(done, "Done", NewerFieldType::Boolean),
        ]),
    });
    let text = |text: &str| NewerValue::String(text.to_owned());
    let row = |id, values: Vec<(Uuid, NewerValue)>| {
        let values = values.into_iter().collect();
        (
            ObjectId::from_uuid(Uuid::from_u128(id)),
            NewerRow { values },
        )
    };
    let database = Document::new(&NewerDatabase {
        schema: Some(BlockRef(SCHEMA)),
        prefix: "BE".to_owned(),
        rows: List::with_ids([
            row(
                11,
                vec![
                    (name, text("Write the guide")),
                    (spent, NewerValue::Duration(90)),
                    (total, text("12 hours")),
                    (done, NewerValue::Duration(1)),
                ],
            ),
            row(
                12,
                vec![(name, text("Ship it")), (spent, NewerValue::Number(3.0))],
            ),
        ]),
    });
    let mut fixture = holding(
        DatabaseSchemaContent::from_bytes(&schema.to_bytes()).expect("the schema reads"),
        DatabaseContent::from_bytes(&database.to_bytes()).expect("the database reads"),
        vec![name, spent, total, done],
        true,
    );
    fixture.edit_view(DatabaseView::set_kind(DatabaseViewKind::Spreadsheet));
    fixture.settle();
    let before = fixture.database();

    fixture
        .harness
        .click(format!("database-view.cell.0.{spent}"));
    fixture.settle();
    fixture
        .harness
        .snapshot("a_cell_or_field_of_a_newer_version_says_so");
    let data = fixture.data();
    for (field, value) in [
        (spent, DatabaseValue::Number(4.0)),
        (total, DatabaseValue::String("none".into())),
        (done, DatabaseValue::Boolean(true)),
    ] {
        for value in [Some(value), None] {
            data.set_cell(
                Line::Row(fixture.row(0)),
                field,
                value.map(CellValue::Value),
            );
            fixture.settle();
        }
    }
    assert_eq!(
        fixture.database(),
        before,
        "what is not read is not written over"
    );
    fixture.set(0, name, DatabaseValue::String("Write it".into()));
    fixture.settle();
    assert_eq!(
        fixture.database().rows[0].value(name),
        Some(&DatabaseValue::String("Write it".into()))
    );

    // A filter that asks for a value matches it, and one for a number it is not does not.
    let shown = |condition| {
        let filter = ViewFilter {
            column: Some(spent.into()),
            condition,
            ..ViewFilter::default()
        };
        let schema = fixture
            .harness
            .content::<DatabaseSchemaContent>(Some(fixture.schema));
        filter.matches(&fixture.database().rows[0], &schema.root().fields())
    };
    assert!(shown(FilterCondition::IsSet));
    assert!(!shown(FilterCondition::IsEmpty));

    fixture.edit_view(DatabaseView::set_kind(DatabaseViewKind::List));
    fixture.settle();
    let line = format!("database-view.list.row.{}", fixture.row(0).as_uuid());
    fixture.harness.click(&line);
    fixture.settle();
    fixture
        .harness
        .snapshot("a_row_of_a_newer_version_says_so_in_its_pane");
}
