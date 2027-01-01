use super::*;

#[test]
fn a_finger_fills_a_series_from_the_menu_of_the_cells() {
    let mut fixture = viewed(&[("Title", DatabaseFieldType::String)]);
    let title = fixture.fields[0];
    let week = vec![(title, DatabaseValue::String("Week 1".into()).into())];
    fixture.data().add_row(week);
    fixture.harness.settle();
    let cell = |row: usize| format!("database-view.cell.{row}.{title}");
    fixture.harness.tap(cell(0));
    fixture.harness.settle();
    fixture
        .harness
        .swipe("database-view.selection.end", cell(1));
    fixture.harness.settle();
    fixture.harness.tap("database-view.cells");
    fixture.harness.settle();
    fixture.harness.tap("database-view.cells.fill-series");
    fixture.harness.settle();
    let rows = fixture.database().rows;
    let titles = rows.iter().map(|row| row.value(title).cloned());
    let weeks = ["Week 1", "Week 2"].map(|week| Some(DatabaseValue::String(week.into())));
    assert!(titles.eq(weeks));
}
