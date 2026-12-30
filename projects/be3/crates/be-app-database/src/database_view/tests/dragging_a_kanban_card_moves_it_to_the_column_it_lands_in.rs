use super::*;

#[test]
fn dragging_a_kanban_card_moves_it_to_the_column_it_lands_in() {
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
    fixture.harness.drag(waiting.center(), finished.center());
    fixture.settle();

    assert_eq!(
        fixture.database().rows[0].value(status),
        Some(&DatabaseValue::Enum(done)),
        "the card must take the status of the column it was dropped in"
    );

    let moved = fixture.harness.rect_of(&fixture.card(0));
    assert!(
        moved.left() >= waiting.right(),
        "the card must now sit in the column it was dropped in"
    );
}
