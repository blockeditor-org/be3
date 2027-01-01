use super::*;

#[test]
fn the_scatter_plot_places_and_selects_a_point_for_each_row() {
    let mut fixture = editor(&[
        ("X", DatabaseFieldType::Number),
        ("Y", DatabaseFieldType::Number),
    ]);
    let (x, y) = (fixture.fields[0], fixture.fields[1]);
    fixture.set(0, x, DatabaseValue::Number(1.0));
    fixture.set(0, y, DatabaseValue::Number(1.0));
    fixture.set(1, x, DatabaseValue::Number(5.0));
    fixture.set(1, y, DatabaseValue::Number(9.0));
    fixture.edit(&DatabaseView::set_scatter_x(
        Database::VIEW_ID,
        Some(x.into()),
    ));
    fixture.edit(&DatabaseView::set_scatter_y(
        Database::VIEW_ID,
        Some(y.into()),
    ));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Scatter,
    ));
    fixture.settle();

    let point = |fixture: &Fixture, row| format!("database-view.point.{}", fixture.row(row));
    let (first, second) = (point(&fixture, 0), point(&fixture, 1));
    let low = fixture.harness.rect_of(&first);
    let high = fixture.harness.rect_of(&second);
    assert!(low.left() < high.left(), "the smaller x sits to the left");
    assert!(low.top() > high.top(), "the smaller y sits lower");

    fixture.harness.click(&second);
    fixture.settle();

    assert!(fixture.harness.shown("dock.tab.row.close"));
    assert!(
        fixture.harness.rect_of(&second).width() > high.width(),
        "the selected point grows"
    );
    fixture
        .harness
        .snapshot("the_scatter_plot_places_and_selects_a_point_for_each_row");
}
