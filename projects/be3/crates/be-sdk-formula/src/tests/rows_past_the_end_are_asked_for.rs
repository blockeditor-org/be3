use super::*;

#[test]
fn rows_past_the_end_are_asked_for() {
    let mut sheets = Sheets::sample();
    let read = sheets.book.read(SCRATCH, "A10 + Budget.A4:B5 + Budget.B4");
    assert_eq!(
        read.needs,
        [(SCRATCH, 10), (BUDGET, 5)].into_iter().collect()
    );
    for (table, rows) in read.needs {
        sheets.change(table, |held| {
            let made = (held.rows.len()..rows).map(|at| Row {
                id: row_id(table, at),
                ..Row::default()
            });
            held.rows.extend(made);
        });
    }
    let formula = sheets.read(SCRATCH, "A10 + SUM(Budget.A4:B5) + Budget.B4");
    sheets.put_cell(at(SCRATCH, 1, 0), Some(Cell::Formula(formula)));
    assert_eq!(sheets.told(at(SCRATCH, 1, 0)), "0");
    sheets.put(at(SCRATCH, 0, 9), "5");
    sheets.put(at(BUDGET, 1, 3), "2");
    assert_eq!(sheets.told(at(SCRATCH, 1, 0)), "9");
    let far = sheets.book.read(SCRATCH, "A99999");
    assert!(far.needs.is_empty());
    assert_eq!(
        far.formula.pieces,
        [FormulaPiece::Text("A99999".to_owned())]
    );
}
