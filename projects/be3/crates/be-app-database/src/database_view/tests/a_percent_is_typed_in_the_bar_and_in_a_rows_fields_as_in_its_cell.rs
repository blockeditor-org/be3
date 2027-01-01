use super::*;
use be_sdk_beui::beui::Modifiers;
use be_type_database::style::{NumberFormat, NumberKind, StylePart};

/// Types `text` in the number that is shown in a control, and keeps it.
fn type_number(fixture: &mut Fixture, text: &str) {
    fixture.harness.click("number.text");
    fixture.settle();
    fixture.harness.type_text(text);
    fixture.harness.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
}

#[test]
fn a_percent_is_typed_in_the_bar_and_in_a_rows_fields_as_in_its_cell() {
    let mut fixture = viewed(&[("Share", DatabaseFieldType::Number)]);
    let share = fixture.fields[0];
    let percent = NumberFormat::of(NumberKind::Percent);
    let part = StylePart::Number(percent.clone());
    fixture.set(0, share, DatabaseValue::Number(0.5));
    fixture.edit(&SchemaField::set_style(share, &part));
    fixture.settle();
    let store = fixture.harness.store();
    store.keep_history::<DatabaseContent>(Some(fixture.database));
    let held = |fixture: &Fixture| {
        let table = fixture.database();
        let row = &table.rows[0];
        let number = row.value(share).cloned();
        (number, row.style(&table.fields()[0]).number)
    };
    let number = |number: f64| Some(DatabaseValue::Number(number));

    fixture
        .harness
        .click(format!("database-view.cell.0.{share}"));
    fixture.settle();
    assert_eq!(fixture.harness.label("number.text"), "50%");
    type_number(&mut fixture, "7");
    assert_eq!(held(&fixture), (number(0.07), percent.clone()));
    assert_eq!(fixture.harness.label("number.text"), "7%");
    let euros = NumberFormat::of(NumberKind::Currency("EUR".to_owned()));
    type_number(&mut fixture, "€5");
    assert_eq!(held(&fixture), (number(5.0), euros.clone()));
    assert_eq!(fixture.harness.label("number.text"), "5");

    // One undo takes back the number and how it is written.
    let database = fixture.database;
    fixture.harness.editor().undo(database);
    fixture.settle();

    let list = DatabaseView::set_kind(Database::VIEW_ID, DatabaseViewKind::List);
    fixture.edit(&list);
    fixture.settle();
    let row = fixture.row(0).as_uuid();
    fixture
        .harness
        .click(format!("database-view.list.row.{row}"));
    fixture.settle();
    assert_eq!(fixture.harness.label("number.text"), "7%");
    type_number(&mut fixture, "12.5");
    assert_eq!(held(&fixture), (number(0.125), percent));
    type_number(&mut fixture, "€5");
    assert_eq!(held(&fixture), (number(5.0), euros));
}
