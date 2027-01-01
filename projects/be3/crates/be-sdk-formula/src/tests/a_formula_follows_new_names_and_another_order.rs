use super::*;

#[test]
fn a_formula_follows_new_names_and_another_order() {
    let mut sheets = Sheets::sample();
    let formula = sheets.read(SCRATCH, "Budget.Budget+Budget.B2+Assumptions.[Tax rate]");
    sheets.put(at(SCRATCH, 0, 0), "=SUM(Budget.B1:B2)");
    sheets.put(at(SCRATCH, 0, 1), "=Budget.B1");
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "40000");
    assert_eq!(sheets.told(at(SCRATCH, 0, 1)), "14000");
    sheets.change(BUDGET, |table| {
        table.name = "Plan [draft]".to_owned();
        table.columns[1].name = "Total cost".to_owned();
        table.rows.swap(1, 2);
    });
    sheets.put(at(ASSUMPTIONS, 0, 2), "VAT");
    assert_eq!(
        sheets.book.show(SCRATCH, &formula).text,
        "[Plan [draft]]].[Total cost]+[Plan [draft]]].B3+Assumptions.VAT",
    );
    assert_eq!(sheets.told(at(SCRATCH, 0, 1)), "14000");
    // A range is all between its corners, wherever those are now.
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "55000");
}
