use super::*;

#[test]
fn searching_a_table_keeps_the_rows_whose_title_matches() {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Count", DatabaseFieldType::Number),
    ]);
    let (name, count) = (fixture.fields[0], fixture.fields[1]);
    for (row, title) in ["Apples", "Pears", "Pineapples"].into_iter().enumerate() {
        fixture.set(row, name, DatabaseValue::String(title.into()));
        fixture.set(row, count, DatabaseValue::Number(row as f64));
    }
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::Spreadsheet,
    ));
    let (apples, pineapples) = (fixture.row(0), fixture.row(2));

    fixture.harness.click("database-view.search");
    fixture.run();
    fixture.harness.type_text("APPLE");
    fixture.settle();

    let lines = fixture.data().lines.get_untracked();
    assert_eq!(
        lines,
        [Line::Row(apples), Line::Row(pineapples), Line::New(0)]
    );
    fixture
        .harness
        .snapshot("searching_a_table_keeps_the_rows_whose_title_matches");
}
