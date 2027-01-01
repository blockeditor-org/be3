use super::*;

/// As a list and a board leave it out. The arrow keys step over it, and it comes back when it is
/// shown again.
#[test]
fn a_spreadsheet_has_no_column_of_a_hidden_field() {
    let mut fixture = named_table(&["Ship it"]);
    let (name, note) = (fixture.fields[0], fixture.fields[1]);
    let (owner, add_owner) = Database::add_field("Owner", DatabaseFieldType::String);
    fixture.edit(&add_owner);
    fixture.settle();
    let column = |field: Uuid| format!("database-view.column.{field}");
    let shown = format!("database-view.shown.{note}");
    fixture.harness.click("database-view.display");
    fixture.settle();
    fixture.harness.click(&shown);
    fixture.settle();
    assert!(!fixture.harness.shown(&column(note)));
    assert!(fixture.harness.shown(&column(owner)));
    fixture
        .harness
        .snapshot("a_spreadsheet_has_no_column_of_a_hidden_field");
    let data = fixture.data();
    data.cells.select(Line::Row(fixture.row(0)), Some(name));
    data.cells.step(0, 1);
    assert_eq!(
        data.cells.picked.get_untracked().and_then(|at| at.column),
        Some(owner)
    );

    fixture.harness.click(&shown);
    fixture.settle();
    assert!(fixture.harness.shown(&column(note)));
}
