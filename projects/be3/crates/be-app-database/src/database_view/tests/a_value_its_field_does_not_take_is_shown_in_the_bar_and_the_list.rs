use super::*;

#[test]
fn a_value_its_field_does_not_take_is_shown_in_the_bar_and_the_list() {
    let mut fixture = editor(&[
        ("Name", DatabaseFieldType::String),
        ("Spent", DatabaseFieldType::Number),
        ("Status", DatabaseFieldType::Enum),
    ]);
    let (name, spent, status) = (fixture.fields[0], fixture.fields[1], fixture.fields[2]);
    fixture.set(0, name, DatabaseValue::String("Ship it".to_owned()));
    fixture.set(0, spent, DatabaseValue::String("a day".to_owned()));
    fixture.set(0, status, DatabaseValue::Enum(Uuid::from_u128(9)));
    fixture.settle();

    let bar = format!("database-view.cell-editor.field.{spent}");
    fixture
        .harness
        .click(format!("database-view.cell.0.{spent}"));
    fixture.settle();
    assert_eq!(fixture.harness.label(&bar), "a day");
    fixture.harness.snapshot("a_value_its_field_does_not_take");
    fixture.harness.click(format!("{bar}.clear"));
    fixture.settle();
    assert_eq!(fixture.database().rows[0].value(spent), None);

    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();
    let shown = fixture.harness.tree();
    assert!(shown.text().contains("Deleted choice"), "{}", shown.text());
}
