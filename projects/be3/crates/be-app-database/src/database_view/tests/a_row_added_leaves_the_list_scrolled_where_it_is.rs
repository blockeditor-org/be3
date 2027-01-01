use super::*;

#[test]
fn a_row_added_leaves_the_list_scrolled_where_it_is() {
    let mut fixture = viewed(&[("Title", DatabaseFieldType::String)]);
    let title = fixture.fields[0];
    let data = fixture.data();
    for index in 0..60 {
        data.new_row(vec![(
            title,
            DatabaseValue::String(format!("Row {index}")).into(),
        )]);
    }
    data.cells.deselect();
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.harness.settle();
    let line = |row: ObjectId| format!("database-view.list.row.{}", row.as_uuid());
    let opened = fixture.row(1);
    fixture.harness.click(line(opened));
    fixture.harness.settle();
    fixture
        .harness
        .scroll("database-view.list", Vec2::new(0.0, 600.0));
    fixture.harness.settle();
    let in_view = |fixture: &Fixture| {
        let stage = fixture.harness.rect_of("database-view.list");
        let row = fixture.order().into_iter().find(|row| {
            fixture.harness.shown(&line(*row))
                && stage.contains_rect(fixture.harness.rect_of(&line(*row)))
        });
        let row = row.expect("the list shows a row");
        (row, fixture.harness.rect_of(&line(row)).top())
    };
    let before = in_view(&fixture);
    assert_ne!(before.0, fixture.row(0), "the list scrolled");

    data.add_row(vec![(
        title,
        DatabaseValue::String("Another".into()).into(),
    )]);
    fixture.harness.settle();
    assert_eq!(in_view(&fixture), before, "the list stays where it was");
}
