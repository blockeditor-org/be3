use be_block_model::{BlockRef, Document, List, Map, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::database::Links;
use crate::database_schema::ChoiceColor;
use crate::style::{CellAlign, NumberFormat, NumberKind, StylePart};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct StyledDatabase {
    prefix: String,
    rows: List<StyledRow>,
    fields: List<SchemaField>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct StyledRow {
    values: Map<Uuid, DatabaseValue>,
    links: Links,
    page: Option<BlockRef>,
    made: Option<Made>,
    bold: Map<Uuid, bool>,
    italic: Map<Uuid, bool>,
    align: Map<Uuid, CellAlign>,
    color: Map<Uuid, Option<ChoiceColor>>,
    highlight: Map<Uuid, Option<ChoiceColor>>,
    number: Map<Uuid, LaterFormat>,
    underline: Map<Uuid, bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct LaterFormat {
    kind: LaterNumberKind,
    decimals: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen, grows)]
enum LaterNumberKind {
    #[default]
    #[schema(default)]
    Plain,
    Percent,
    Currency(String),
    Fraction(u32),
}

/// A number format and a part of a style that only a later build has: the cell is changed as any
/// other, and both are there once the later build reads it again.
#[test]
fn a_style_of_a_later_build_locks_nothing_and_is_kept() {
    let (cost, add_cost) = Database::add_field("Cost", DatabaseFieldType::Number);
    let fields = edited(&DatabaseContent::default(), [add_cost]);
    let fraction = LaterFormat {
        kind: LaterNumberKind::Fraction(8),
        decimals: Some(2),
    };
    let row = StyledRow {
        values: [(cost, DatabaseValue::Number(1.5))].into_iter().collect(),
        number: [(cost, fraction.clone())].into_iter().collect(),
        underline: [(cost, true)].into_iter().collect(),
        ..StyledRow::default()
    };
    let later = Document::new(&StyledDatabase {
        rows: [row].into_iter().collect(),
        fields: fields.root().fields.clone(),
        ..StyledDatabase::default()
    });

    let mut held = DatabaseContent::from_bytes(&later.to_bytes()).expect("it reads");
    let table = held.root();
    let (field, item) = (&table.fields()[0], &table.rows[0]);
    let (id, row) = (item.id, &item.value);
    assert!(!field.locks(row) && !held.is_locked(id));
    let NumberKind::Later(_) = row.style(field).number.kind else {
        panic!("it is a later build's");
    };
    held.apply(&row.set_style(id, field, [StylePart::Bold(true)]));
    let two = Some(DatabaseValue::Number(2.0).into());
    held.apply(&row.set_cell(id, cost, two, Made::default()));

    let saved = Document::<StyledDatabase>::from_bytes(&held.to_bytes()).expect("it reads");
    let row = &saved.root().rows[0];
    assert_eq!(row.number.get(&cost), Some(&fraction));
    assert_eq!(row.underline.get(&cost), Some(&true));
    assert_eq!(row.bold.get(&cost), Some(&true));
    assert_eq!(row.values.get(&cost), Some(&DatabaseValue::Number(2.0)));

    // It is no reason not to choose another.
    let plain = [StylePart::Number(NumberFormat::default())];
    held.apply(&held.root().rows[0].set_style(id, field, plain));
    assert!(held.root().rows[0].number.is_empty());
}
