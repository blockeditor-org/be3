use super::*;
use be_type_database::style::{NumberFormat, NumberKind, StylePart};

#[test]
fn a_cell_that_is_worked_out_says_from_what_in_its_rows_fields() {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Each", DatabaseFieldType::Number),
        ("Total", DatabaseFieldType::Number),
        ("Share", DatabaseFieldType::Number),
    ]);
    let [name, each, total, share] = fixture.fields[..] else {
        unreachable!("there are four");
    };
    fixture.set(0, name, DatabaseValue::String("Tickets".into()));
    fixture.set(0, each, DatabaseValue::Number(20.0));
    let euros = NumberFormat::of(NumberKind::Currency("EUR".to_owned()));
    fixture.edit(&SchemaField::set_style(total, &StylePart::Number(euros)));
    fixture.settle();
    let data = fixture.data();
    data.type_formula(None, total, "Each*12");
    data.type_formula(None, share, "Each/0");
    let list = DatabaseView::set_kind(Database::VIEW_ID, DatabaseViewKind::List);
    fixture.edit(&list);
    fixture.settle();
    let row = fixture.row(0);
    data.open_row(row);
    fixture.settle();
    fixture
        .harness
        .snapshot("a_cell_that_is_worked_out_says_from_what_in_its_rows_fields");

    let edited = DatabaseValue::Number(3.0).into();
    data.set_value(row, total, Some(edited));
    fixture.settle();
    let held = data.row(row).and_then(|row| row.value(total).cloned());
    assert_eq!(held, Some(DatabaseValue::Number(240.0)));
}
