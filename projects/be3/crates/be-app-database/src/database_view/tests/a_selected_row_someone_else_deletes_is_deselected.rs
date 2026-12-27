use super::*;

#[test]
fn a_selected_row_someone_else_deletes_is_deselected() {
    let mut fixture = named_table(&["alpha", "beta"]);
    let (name, database) = (fixture.fields[0], fixture.database);
    let beta = fixture.row(1);

    fixture
        .harness
        .click(format!("database-view.cell.1.{name}"));
    fixture.settle();
    let selected = fixture.data().selected.get_untracked();
    assert_eq!(selected.map(|held| held.line), Some(Line::Row(beta)));

    fixture
        .harness
        .edit::<DatabaseContent>(Some(database), &Database::remove_row(beta));
    fixture.settle();

    assert_eq!(fixture.data().selected.get_untracked(), None);
    assert_eq!(
        fixture.harness.label("database-view.cell-editor.cell"),
        "Select a cell"
    );
}
