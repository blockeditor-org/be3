use super::*;

#[test]
fn what_is_gone_says_so() {
    let mut sheets = Sheets::sample();
    let gone = |gone: Gone| Value::Error(Error::Gone(gone));
    sheets.put(at(SCRATCH, 0, 0), "=Budget.B2");
    sheets.put(at(SCRATCH, 0, 1), "=SUM(Budget.Budget)");
    sheets.put(at(SCRATCH, 0, 2), "=SUM(Budget.A1:B2)");
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "26000");
    assert_eq!(sheets.told(at(SCRATCH, 0, 1)), "55000");
    assert_eq!(sheets.told(at(SCRATCH, 0, 2)), "40000");
    sheets.change(BUDGET, |table| drop(table.rows.remove(1)));
    assert_eq!(sheets.value(at(SCRATCH, 0, 0)), gone(Gone::Row));
    assert_eq!(sheets.told(at(SCRATCH, 0, 1)), "29000");
    assert_eq!(sheets.value(at(SCRATCH, 0, 2)), gone(Gone::Row));
    sheets.change(BUDGET, |table| drop(table.columns.remove(1)));
    assert_eq!(sheets.value(at(SCRATCH, 0, 1)), gone(Gone::Column));
    sheets.book.set_table(BUDGET, Source::Gone);
    assert_eq!(sheets.value(at(SCRATCH, 0, 1)), gone(Gone::Table));
    sheets.put(at(SCRATCH, 1, 0), "=IFERROR(A2, 0)");
    assert_eq!(sheets.told(at(SCRATCH, 1, 0)), "0");
    // What can't be read here or now is no 0 to a person who doesn't know.
    for (source, error) in [
        (Source::Denied, Error::Denied),
        (Source::Loading, Error::Loading),
    ] {
        sheets.book.set_table(BUDGET, source);
        assert_eq!(sheets.value(at(SCRATCH, 1, 0)), Value::Error(error));
    }
    let table = sheets.tables[&SCRATCH].rows[0].cells[&column_id(SCRATCH, 0)].clone();
    let Cell::Formula(formula) = table else {
        panic!("no formula");
    };
    assert_eq!(sheets.book.show(SCRATCH, &formula).text, "#LOADING");
}
