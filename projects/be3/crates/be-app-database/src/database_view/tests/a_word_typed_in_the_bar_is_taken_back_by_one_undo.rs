use super::*;

#[test]
fn a_word_typed_in_the_bar_is_taken_back_by_one_undo() {
    let mut fixture = text_editor();
    let (database, field) = (fixture.database, fixture.fields[0]);
    let named = |name: &str| DatabaseValue::String(name.to_owned());
    fixture.set(0, field, named("old "));
    fixture.run();
    let store = fixture.harness.store();
    store.keep_history::<DatabaseContent>(Some(database));
    fixture
        .harness
        .click(format!("database-view.cell.0.{field}"));
    fixture.run();
    fixture
        .harness
        .click(format!("database-view.cell-editor.field.{field}"));
    for letter in ["a", "l", "p", "h", "a"] {
        fixture.harness.type_text(letter);
        fixture.run();
    }
    let held = |fixture: &Fixture| fixture.database().rows[0].value(field).cloned();
    assert_eq!(held(&fixture), Some(named("old alpha")));
    fixture.harness.editor().undo(database);
    fixture.run();
    assert_eq!(held(&fixture), Some(named("old ")));
}
