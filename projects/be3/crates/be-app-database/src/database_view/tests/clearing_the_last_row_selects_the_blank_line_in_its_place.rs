use super::*;
use be_sdk_beui::be_block_content::Undo;
use be_sdk_beui::beui::Modifiers;
use be_type_database::database::Made;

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
            .cells
            .picked
            .get_untracked()
            .map(|held| held.row),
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
    data.cells.select(Line::Row(last), Some(name));
    let store = fixture.harness.store();
    let database = Some(fixture.database);
    let held = store.content::<DatabaseContent>(database);
    let clearing = Database::set_cell(&held, Made::default(), 3, name, None);
    let step = held.step(&clearing).expect("it can be undone");
    data.set_cell(Line::Row(last), name, None);
    fixture.settle();
    assert_eq!(fixture.order().len(), 2);
    assert_eq!(fixture.harness.label(cell), "A4");
    assert_eq!(fixture.row(1), gamma);

    // Undone, the row is there again and selected.
    let held = store.content::<DatabaseContent>(database);
    for edit in held.revert(&step) {
        store.edit::<DatabaseContent>(database, &edit);
    }
    fixture.settle();
    assert_eq!(fixture.order().len(), 4);
    assert_eq!(
        data.cells.picked.get_untracked().map(|held| held.row),
        Some(Line::Row(last))
    );
    assert_eq!(fixture.harness.label(cell), "A4");
}
