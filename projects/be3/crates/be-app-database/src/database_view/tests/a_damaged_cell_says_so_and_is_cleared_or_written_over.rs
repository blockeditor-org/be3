use be_block_model::{Document, List, Map, Misread, Model};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct DamagedDatabase {
    prefix: String,
    rows: List<DamagedRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct DamagedRow {
    values: Map<Uuid, DamagedCell>,
}

/// As `DatabaseValue`, but its number is a text.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum DamagedValue {
    String(String),
    Number(String),
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum DamagedCell {
    Value(DamagedValue),
}

/// A damaged cell is said to be that, not of a newer version, and as it holds nothing to lose it
/// is cleared or written over.
#[test]
fn a_damaged_cell_says_so_and_is_cleared_or_written_over() {
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    let (spent, add_spent) = Database::add_field("Spent", DatabaseFieldType::Number);
    let row = DamagedRow {
        values: [
            (
                name,
                DamagedCell::Value(DamagedValue::String("Ship it".to_owned())),
            ),
            (
                spent,
                DamagedCell::Value(DamagedValue::Number("much".to_owned())),
            ),
        ]
        .into_iter()
        .collect(),
    };
    let database = Document::new(&DamagedDatabase {
        prefix: "BE".to_owned(),
        rows: List::with_ids([
            (ObjectId::from_uuid(Uuid::from_u128(11)), row.clone()),
            (ObjectId::from_uuid(Uuid::from_u128(12)), row),
        ]),
    });
    let mut database =
        DatabaseContent::from_bytes(&database.to_bytes()).expect("the database reads");
    database.apply(&add_name);
    database.apply(&add_spent);
    let mut fixture = holding(database, vec![name, spent], true);
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Spreadsheet,
    ));
    fixture.settle();
    let held = |fixture: &Fixture, row: usize| {
        let database = fixture.database();
        let row = &database.rows[row];
        (row.value(spent).cloned(), row.misread(spent))
    };
    assert_eq!(held(&fixture, 0), (None, Some(Misread::Damaged)));

    fixture
        .harness
        .click(format!("database-view.cell.0.{spent}"));
    fixture.settle();
    fixture.harness.snapshot("a_damaged_cell_says_so");
    fixture
        .harness
        .click(format!("database-view.cell-editor.field.{spent}.clear"));
    fixture.settle();
    assert_eq!(held(&fixture, 0), (None, None));

    let written = DatabaseValue::Number(4.0);
    fixture.set(1, spent, written.clone());
    fixture.settle();
    assert_eq!(held(&fixture, 1), (Some(written), None));
}
