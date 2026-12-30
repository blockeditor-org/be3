use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

#[test]
fn the_fields_open_beside_the_table_and_change_there() {
    let mut fixture = text_editor();
    let name = fixture.fields[0];
    fixture.set(0, name, DatabaseValue::String("Ship it".into()));
    fixture.settle();
    let column = format!("database-view.column.{name}");
    fixture.harness.click("database-view.display");
    fixture.settle();
    fixture.harness.click("database-view.columns");
    fixture.settle();
    fixture.harness.click("database-schema.add-field");
    fixture.settle();

    let fields = fixture.database().fields();
    let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(names, ["Name", "Field"]);
    let beside = fixture.harness.rect_of(&column);
    let panel = fixture.harness.rect_of("database.fields");
    assert!(
        beside.right() <= panel.left() + 1.0,
        "{beside:?} beside {panel:?}"
    );
    fixture
        .harness
        .snapshot("the_fields_open_beside_the_table_and_change_there");

    fixture.harness.set_size(PHONE);
    fixture.settle();
    assert!(fixture.harness.shown("database.fields"));
    fixture
        .harness
        .snapshot("on_a_phone_the_fields_open_below_the_table");
}
