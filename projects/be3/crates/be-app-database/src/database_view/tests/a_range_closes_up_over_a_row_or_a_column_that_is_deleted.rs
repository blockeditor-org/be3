use super::*;

#[test]
fn a_range_closes_up_over_a_row_or_a_column_that_is_deleted() {
    let kinds = ["A", "B", "Sum"].map(|name| (name, DatabaseFieldType::Number));
    let mut fixture = viewed(&kinds);
    let sum = fixture.fields[2];
    for row in 0..3 {
        for column in 0..2 {
            let number = DatabaseValue::Number((row * 2 + column + 1) as f64);
            fixture.set(row, fixture.fields[column], number);
        }
    }
    fixture.settle();
    let data = fixture.data();
    let first = Line::Row(fixture.row(0));
    data.type_formula(Some(first), sum, "SUM(A1:B3)");
    fixture.settle();
    let formula = |fixture: &Fixture| {
        let held = data.formula(Some(Line::Row(fixture.row(0))), sum);
        data.formula_text(&held.expect("the first row has one"))
    };

    data.remove_row(fixture.row(2));
    fixture.settle();
    assert_eq!(formula(&fixture).as_deref(), Some("=SUM(A1:B2)"));

    data.open_fields();
    fixture.settle();
    let b = fixture.fields[1];
    fixture.harness.click(format!("database-schema.delete.{b}"));
    fixture.settle();
    assert_eq!(formula(&fixture).as_deref(), Some("=SUM(A1:A2)"));
}
