use be_block_model::ObjectId;
use be_type_database::database::{Database, DatabaseContent, DatabaseValue, Made};
use be_type_database::database_schema::{DatabaseFieldType, HoldsFields as _, SchemaField};

use super::*;
use crate::close_ranges;

#[test]
fn a_table_closes_its_ranges_up_over_rows_about_to_go() {
    let mut content = DatabaseContent::default();
    let (number, add) = Database::add_field("Number", DatabaseFieldType::Number);
    content.apply(&add);
    let (sum, add) = Database::add_field("Sum", DatabaseFieldType::Number);
    content.apply(&add);
    let value = DatabaseValue::Number(1.0);
    for row in 0..4 {
        let cell = Some(value.clone().into());
        content.apply(&Database::set_cell(
            &content,
            Made::default(),
            row,
            number,
            cell,
        ));
    }
    let rows = content.ids(ObjectId::ROOT, Database::ROWS);
    let mut book = Book::default();
    let of_field = |field: Uuid, name: &str| Column {
        column: field.into(),
        name: name.to_owned(),
        options: Vec::new(),
        formula: None,
    };
    book.set_table(
        COSTS,
        Source::Table(Table {
            name: String::new(),
            columns: vec![of_field(number, "Number"), of_field(sum, "Sum")],
            rows: (rows.iter())
                .map(|row| Row {
                    id: row.as_uuid(),
                    ..Row::default()
                })
                .collect(),
        }),
    );
    let formula = |text: &str| book.read(COSTS, text).formula;
    let cell = DatabaseValue::Formula(formula("SUM(A1:A4)"));
    content.apply(&Database::set_value(rows[1], sum, Some(&cell)));
    content.apply(&SchemaField::set_formula(sum, Some(formula("SUM(A3:A4)"))));

    let nothing = close_ranges(&content, COSTS, |going| {
        going == Going::Row(rows[1].as_uuid())
    });
    assert!(nothing.0.is_empty());

    let edit = close_ranges(&content, COSTS, |going| {
        going == Going::Row(rows[3].as_uuid())
    });
    content.apply(&edit);
    let shown = |formula: &Formula| book.show(COSTS, formula).text;
    let field = content.field(ObjectId::from_uuid(sum), SchemaField::FORMULA);
    assert_eq!(field.as_ref().map(shown).as_deref(), Some("SUM(A3:A3)"));
    let read = content.field(rows[1], be_type_database::database::DatabaseRow::VALUES);
    let Some(DatabaseValue::Formula(held)) = read.get(&sum) else {
        panic!("the cell has no formula");
    };
    assert_eq!(shown(held), "SUM(A1:A3)");
}
