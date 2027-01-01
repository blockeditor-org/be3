use super::*;

#[test]
fn a_long_chain_and_a_long_column_are_worked_out() {
    const ROWS: usize = 5000;
    let table = Uuid::from_u128(0x600);
    let mut sheets = Sheets::default();
    let rows = vec!["|"; ROWS];
    sheets.add(table, "Long", &["Amount", "So far"], &rows);
    let first = sheets.read(table, "A1");
    let next = sheets.read(table, "B1 + A2");
    sheets.change(table, |_| {});
    let formulas: Vec<Formula> = (0..ROWS)
        .map(|row| match row {
            0 => first.clone(),
            _ => sheets.book.copied(table, &next, 0, row as isize - 1),
        })
        .collect();
    sheets.change(table, |held| {
        for (row, formula) in held.rows.iter_mut().zip(formulas) {
            let amount = Cell::Value(Value::Number(1.0));
            row.cells.insert(column_id(table, 0), amount);
            row.cells
                .insert(column_id(table, 1), Cell::Formula(formula));
        }
    });
    let last = at(table, 1, ROWS - 1);
    assert_eq!(sheets.value(last), Value::Number(5000.0));
    assert_eq!(sheets.put(at(table, 0, 0), "2").len(), ROWS);
    assert_eq!(sheets.value(last), Value::Number(5001.0));
    assert_eq!(sheets.put(at(table, 0, ROWS - 1), "2"), [last]);
    // Each row's share of the whole column.
    sheets.change(table, |held| {
        for row in &mut held.rows {
            row.cells.remove(&column_id(table, 1));
        }
    });
    sheets.set_column(table, 1, "Amount / SUM(Amount)");
    assert_eq!(sheets.value(last), Value::Number(2.0 / 5002.0));
    sheets.value(at(table, 1, 0));
    assert_eq!(sheets.put(at(table, 0, 7), "3").len(), 2);
}
