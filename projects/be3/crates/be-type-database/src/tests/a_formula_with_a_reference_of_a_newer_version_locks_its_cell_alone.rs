use be_block_model::{Document, List, Map, Misread, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::formula::{ReferredCell, ReferredColumn, ReferredRange};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct ReferringDatabase {
    prefix: String,
    rows: List<ReferringRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct ReferringRow {
    values: Map<Uuid, ReferringCell>,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ReferringCell {
    Value(DatabaseValue),
    Formula(ReferringFormula),
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
struct ReferringFormula {
    pieces: Vec<ReferringPiece>,
}

/// As `FormulaPiece`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum ReferringPiece {
    Text(String),
    Column(ReferredColumn),
    Cell(ReferredCell),
    Range(ReferredRange),
    WholeRow(Uuid),
}

#[test]
fn a_formula_with_a_reference_of_a_newer_version_locks_its_cell_alone() {
    let (total, add_total) = Database::add_field("Total", DatabaseFieldType::Number);
    let (note, add_note) = Database::add_field("Note", DatabaseFieldType::String);
    let pieces = vec![
        ReferringPiece::Text("SUM(".into()),
        ReferringPiece::WholeRow(Uuid::new_v4()),
        ReferringPiece::Text(")".into()),
    ];
    let row = ReferringRow {
        values: [
            (total, ReferringCell::Formula(ReferringFormula { pieces })),
            (
                note,
                ReferringCell::Value(DatabaseValue::String("kept".into())),
            ),
        ]
        .into_iter()
        .collect(),
    };
    let newer = Document::new(&ReferringDatabase {
        rows: [row].into_iter().collect(),
        ..ReferringDatabase::default()
    });
    let table = DatabaseContent::from_bytes(&newer.to_bytes()).expect("the table reads");
    let table = edited(&table, [add_total, add_note]).root();
    let fields = table.fields();
    let row = &table.rows[0];
    assert_eq!(row.cell(&fields[0]), None);
    assert_eq!(row.misread(total), Some(Misread::Newer));
    assert!(fields[0].locks(row));
    assert!(!fields[1].locks(row));
    let kept = DatabaseValue::String("kept".into());
    assert_eq!(row.value(note), Some(&kept));
}
