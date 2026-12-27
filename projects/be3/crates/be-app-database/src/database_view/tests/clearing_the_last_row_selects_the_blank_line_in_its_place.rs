use super::*;
use be_sdk_beui::beui::Modifiers;

#[test]
fn clearing_the_last_row_selects_the_blank_line_in_its_place() {
    let mut fixture = named_table(&["alpha", "beta"]);
    let name = fixture.fields[0];
    let cell = "database-view.cell-editor.cell";

    fixture
        .harness
        .click(format!("database-view.cell.1.{name}"));
    fixture.settle();
    fixture.harness.key(Key::Delete, Modifiers::NONE);
    fixture.settle();

    assert_eq!(fixture.order().len(), 1, "the blank row went");
    assert_eq!(
        fixture
            .data()
            .selected
            .get_untracked()
            .map(|held| held.line),
        Some(Line::New(0))
    );
    assert_eq!(
        fixture.harness.label(cell),
        "A2",
        "the same cell of the table"
    );

    fixture
        .harness
        .click(format!("database-view.cell-editor.field.{name}"));
    fixture.harness.type_text("gamma");
    fixture.settle();

    let gamma = fixture.row(1);
    assert_eq!(fixture.database().title(gamma, Some(name)), "gamma");
    assert_eq!(fixture.harness.label(cell), "A2");

    // The rows blank before it go with the last.
    fixture.set(3, name, DatabaseValue::String("epsilon".into()));
    fixture.settle();
    assert_eq!(fixture.order().len(), 4);
    let data = fixture.data();
    let last = fixture.row(3);
    data.select(Line::Row(last), Some(name));
    data.set_cell(Line::Row(last), name, None);
    fixture.settle();
    assert_eq!(fixture.order().len(), 2);
    assert_eq!(fixture.harness.label(cell), "A4");
    assert_eq!(fixture.row(1), gamma);
}
