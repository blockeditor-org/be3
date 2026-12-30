use be_block_model::BlockRef;

use super::*;
use crate::database::DatabaseRow;
use crate::formula::{CellPlace, FormulaPiece, ReferredCell, ReferredColumn, ReferredRange};

fn text(text: &str) -> FormulaPiece {
    FormulaPiece::Text(text.into())
}

/// `SUM(column of table)-cell of this table*range of table`.
fn formula(table: Uuid) -> Formula {
    let at = CellPlace {
        field: Uuid::from_u128(1),
        row: Uuid::from_u128(2),
        field_moves: true,
        row_moves: false,
    };
    let there = Some(BlockRef(table));
    let column = ReferredColumn {
        table: there,
        field: at.field,
        rows: ReferredRows::All,
    };
    let pieces = vec![
        text("SUM("),
        FormulaPiece::Column(column),
        text(")-"),
        FormulaPiece::Cell(ReferredCell { table: None, at }),
        text("*"),
        FormulaPiece::Range(ReferredRange {
            table: there,
            from: at,
            to: at,
        }),
    ];
    Formula {
        pieces,
        ..Formula::default()
    }
}

/// A table copied along with one its formulas name asks the copy. One that is gone stays named, as a
/// formula says that it is gone.
#[test]
fn formulas_follow_the_tables_they_name() {
    let [gone, old, new] = [(); 3].map(|()| Uuid::new_v4());
    let (every, add) = Database::add_field("Total", DatabaseFieldType::Number);
    let own = Uuid::new_v4();
    let of_field = SchemaField::FORMULA.set(ObjectId::from_uuid(every), &Some(formula(old)));
    let mut table = edited(&DatabaseContent::default(), [add, of_field.into()]);
    for (row, named) in [gone, old].into_iter().enumerate() {
        let cell = Some(CellValue::Formula(formula(named)));
        table.apply(&Database::set_cell(&table, Made::default(), row, own, cell));
    }
    let mut named = table.block_refs();
    named.sort();
    let mut wanted = [gone, old];
    wanted.sort();
    assert_eq!(named, wanted);

    for change in [ChildChange::Replace { old, new }, ChildChange::Delete(gone)] {
        let operations = table.child_operations(change, 0);
        let operations = operations.expect("a table takes child changes");
        table = edited(&table, operations);
    }

    let table = table.root();
    let cell = |row: usize| table.rows[row].values.get(&own);
    assert_eq!(cell(0), Some(&Cell::Formula(formula(gone))));
    assert_eq!(cell(1), Some(&Cell::Formula(formula(new))));
    assert_eq!(table.fields[0].formula, Some(formula(new)));

    // Every row has the field's formula, until it holds something else there.
    let field = &table.fields()[0];
    let row = DatabaseRow::default();
    assert_eq!(row.cell(field), Some(CellValue::Formula(formula(new))));
    let value = DatabaseValue::Number(3.0);
    let row = DatabaseRow {
        values: [(every, value.clone().into())].into_iter().collect(),
        ..DatabaseRow::default()
    };
    assert_eq!(row.cell(field), Some(CellValue::Value(value)));
}
