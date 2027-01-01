use super::*;
use be_type_database::database_view::FilterCondition;

#[test]
fn rows_are_sorted_and_filtered_by_what_formulas_come_to() {
    let kinds = ["A", "B"].map(|name| (name, DatabaseFieldType::Number));
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["1"], &["2"], &["3"]]);
    for line in 0..3 {
        enter(&mut harness, line, fields[1], "=10 - A");
    }
    let sort = Some((fields[1].into(), SortDirection::Ascending));
    let sort = DatabaseView::default().set_sort(Database::VIEW_ID, sort);
    harness.edit::<DatabaseContent>(None, &sort);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 3), "3|7\n2|8\n1|9");
    enter(&mut harness, 0, fields[0], "0");
    assert_eq!(shown(&mut harness, &fields, 3), "2|8\n1|9\n0|10");

    let (_, filter) = DatabaseView::add_filter(
        Database::VIEW_ID,
        fields[1].into(),
        FilterCondition::AnyOf,
        [8.0, 9.0].map(|number| Wanted::Value(DatabaseValue::Number(number))),
    );
    harness.edit::<DatabaseContent>(None, &filter);
    harness.run();
    assert_eq!(shown(&mut harness, &fields, 2), "2|8\n1|9");
}
