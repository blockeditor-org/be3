use super::*;

#[test]
fn a_filter_on_a_checkbox_asks_for_the_value_it_holds() {
    let mut fixture = viewed(&[
        ("Name", DatabaseFieldType::String),
        ("Paid", DatabaseFieldType::Boolean),
    ]);
    let (name, paid) = (fixture.fields[0], fixture.fields[1]);
    for (row, title) in ["Rent", "Water"].into_iter().enumerate() {
        fixture.set(row, name, DatabaseValue::String(title.into()));
        fixture.set(row, paid, DatabaseValue::Boolean(row == 0));
    }
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.settle();
    let shown = |fixture: &Fixture| {
        [0, 1].map(|row| {
            let line = format!("database-view.list.row.{}", fixture.row(row).as_uuid());
            fixture.harness.shown(&line)
        })
    };
    assert_eq!(shown(&fixture), [true, true]);

    fixture.harness.click("database-view.filters.add");
    fixture.settle();
    fixture
        .harness
        .click(format!("database-view.filters.field.{paid}"));
    fixture.settle();
    assert_eq!(shown(&fixture), [true, false]);

    let filter = fixture.view_state().filters.get_index(0).unwrap().id;
    fixture.harness.click(format!(
        "database-view.filter.{}.field.{paid}",
        filter.as_uuid()
    ));
    fixture.settle();
    assert_eq!(shown(&fixture), [false, true]);
    assert_eq!(fixture.view_state().filters[0].values.len(), 1);
}
