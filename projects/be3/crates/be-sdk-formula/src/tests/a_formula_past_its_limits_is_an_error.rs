use super::*;

#[test]
fn a_formula_past_its_limits_is_an_error() {
    use crate::{MAX_DEPTH, MAX_LENGTH};
    let mut sheets = Sheets::sample();
    let place = at(SCRATCH, 0, 0);
    let limit = Value::Error(Error::Limit);
    let sum = |count: usize| vec!["1"; count].join("+");
    let longest = MAX_LENGTH / 2;
    assert_eq!(
        sheets.result(place, &sum(longest)),
        Value::Number(longest as f64)
    );
    assert_eq!(sheets.result(place, &sum(longest + 1)), limit);
    let nested = |depth: usize| format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(
        sheets.result(place, &nested(MAX_DEPTH - 1)),
        Value::Number(1.0)
    );
    assert_eq!(sheets.result(place, &nested(MAX_DEPTH)), limit);
    assert_eq!(
        sheets.result(place, &format!("{}1", "-".repeat(MAX_DEPTH))),
        limit
    );
    assert_eq!(
        sheets.result(place, &format!("1{}", "%".repeat(MAX_DEPTH))),
        limit
    );
}
