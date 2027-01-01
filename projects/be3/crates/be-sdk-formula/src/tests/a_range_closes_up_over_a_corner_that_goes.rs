use super::*;

#[test]
fn a_range_closes_up_over_a_corner_that_goes() {
    let sheets = Sheets::sample();
    let formula = sheets.read(SCRATCH, "SUM(A1:C3) + C3:A1 + A1 + Budget.A1:B2");
    let without = |going: &[Going]| {
        let formula = sheets
            .book
            .without(SCRATCH, &formula, |one| going.contains(&one))?;
        Some(sheets.book.show(SCRATCH, &formula).text)
    };
    let row = |at: usize| Going::Row(row_id(SCRATCH, at));
    let column = |at: usize| Going::Column(column_id(SCRATCH, at));
    let closed = |text: &str| Some(text.to_owned());
    assert_eq!(without(&[row(1), column(1)]), None);
    assert_eq!(
        without(&[row(0)]),
        closed("SUM(A2:C3) + C3:A2 + A1 + Budget.A1:B2")
    );
    assert_eq!(
        without(&[row(2), column(0), column(1)]),
        closed("SUM(C1:C2) + C2:C1 + A1 + Budget.A1:B2"),
    );
    assert_eq!(without(&[row(0), row(1), row(2)]), None);
}
