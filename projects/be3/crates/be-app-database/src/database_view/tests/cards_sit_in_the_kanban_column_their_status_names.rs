use super::*;

#[test]
fn cards_sit_in_the_kanban_column_their_status_names() {
    let mut fixture = editor(&[
        ("Status", DatabaseFieldType::Enum),
        ("Name", DatabaseFieldType::String),
    ]);
    let (status, name) = (fixture.fields[0], fixture.fields[1]);
    let todo = fixture.option(status, "To do");
    let done = fixture.option(status, "Done");
    fixture.set(0, status, DatabaseValue::Enum(todo));
    fixture.set(0, name, DatabaseValue::String("Write it".into()));
    fixture.set(1, status, DatabaseValue::Enum(done));
    fixture.set(1, name, DatabaseValue::String("Ship it".into()));
    fixture.edit(&DatabaseView::set_group_by(
        Database::VIEW_ID,
        Some(status.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Kanban,
    ));
    fixture.settle();

    let waiting = fixture.harness.rect_of(&fixture.card(0));
    let finished = fixture.harness.rect_of(&fixture.card(1));
    assert!(
        waiting.right() <= finished.left(),
        "the two cards share a column"
    );
    assert!(
        fixture
            .harness
            .label(&fixture.card(0))
            .ends_with("Write it")
    );

    let second = fixture.card(1);
    fixture.harness.click(&second);
    fixture.settle();

    assert!(fixture.harness.shown("dock.tab.row.close"));
    fixture
        .harness
        .snapshot("cards_sit_in_the_kanban_column_their_status_names");
    fixture.harness.snapshot_looks("a_board");
}
