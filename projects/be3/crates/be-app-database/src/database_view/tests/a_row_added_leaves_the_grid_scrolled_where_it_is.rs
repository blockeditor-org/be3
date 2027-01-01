use super::*;

#[test]
fn a_row_added_leaves_the_grid_scrolled_where_it_is() {
    let mut fixture = viewed(&[("Title", DatabaseFieldType::String)]);
    let title = fixture.fields[0];
    let data = fixture.data();
    let titled = |text: String| vec![(title, DatabaseValue::String(text).into())];
    for index in 0..60 {
        data.add_row(titled(format!("Row {index}")));
    }
    fixture.harness.settle();
    let cell = |row: usize| format!("database-view.cell.{row}.{title}");
    fixture.harness.click(cell(1));
    fixture.harness.settle();
    fixture.harness.scroll(cell(4), Vec2::new(0.0, 600.0));
    fixture.harness.settle();
    let top = |fixture: &Fixture| {
        let row = (0..60).find(|row| fixture.harness.shown(&cell(*row)));
        let row = row.expect("the grid shows a row");
        (row, fixture.harness.rect_of(&cell(row)).top())
    };
    let before = top(&fixture);
    assert!(before.0 > 1, "the grid scrolled");

    data.add_row(titled("Another".into()));
    fixture.harness.settle();
    assert_eq!(top(&fixture), before, "it stays where it was");
}
