use super::*;

#[test]
fn two_tables_of_one_name_are_told_apart() {
    let mut sheets = Sheets::sample();
    sheets.add(Uuid::from_u128(0x500), "Budget", &["Budget"], &["1"]);
    assert_eq!(
        sheets.result(at(SCRATCH, 0, 0), "SUM(Budget.Budget)"),
        Value::Number(55000.0)
    );
    assert_eq!(
        sheets.result(at(SCRATCH, 0, 0), "SUM([Budget (2)].Budget)"),
        Value::Number(1.0),
    );
    assert_eq!(
        sheets.shown(SCRATCH, "SUM([budget (2)].Budget)"),
        "SUM([Budget (2)].Budget)",
    );
}
