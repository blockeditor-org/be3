use super::*;
use be_sdk_beui::beui::Modifiers;
use be_type_database::database_schema::DatabaseNumberScale;

#[test]
fn a_number_its_field_does_not_take_is_not_kept_in_the_bar() {
    let mut fixture = viewed(&[("Size", DatabaseFieldType::Number)]);
    let size = fixture.fields[0];
    fixture.set(0, size, DatabaseValue::Number(2.0));
    let logarithmic = DatabaseNumberScale::Logarithmic;
    fixture.edit(&SchemaField::set_scale(size, logarithmic));
    fixture.settle();
    fixture
        .harness
        .click(format!("database-view.cell.0.{size}"));
    fixture.settle();
    fixture.harness.click("number.text");
    fixture.settle();
    fixture.harness.type_text("-5");
    fixture.harness.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(fixture.harness.label("number.text"), "2");
    let held = fixture.database().rows[0].value(size).cloned();
    assert_eq!(held, Some(DatabaseValue::Number(2.0)));
}
