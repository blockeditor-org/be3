use super::*;

#[test]
fn a_change_gives_what_working_it_all_out_does() {
    // Edits in a fixed order that reach every way a cell is read, each against a new book.
    let mut sheets = Sheets::sample();
    let mut random = 7_u32;
    let mut next = |below: usize| {
        random = random.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (random >> 16) as usize % below
    };
    let formulas = [
        "=A1",
        "=B2 + 1",
        "=C3",
        "=SUM(A1:B2)",
        "=SUM(C)",
        "=[A name]",
        "=SUM(B:B)",
        "=B2B",
        "=Budget.B1",
        "=SUM(Budget.Left)",
        "=IFERROR(C1, 4)",
        "3",
        "",
        "x",
    ];
    for step in 0..400 {
        let place = at(SCRATCH, next(3), next(3));
        match next(8) {
            0 => {
                let (a, b) = (next(3), next(3));
                sheets.change(SCRATCH, |table| table.rows.swap(a, b));
            }
            1 => {
                let text = formulas[next(11)].trim_start_matches('=');
                sheets.set_column(SCRATCH, place.column.id().as_u128() as usize % 16, text);
            }
            2 => drop(sheets.put(at(BUDGET, 1, next(3)), formulas[11 + next(3)])),
            _ => drop(sheets.put(place, formulas[next(formulas.len())])),
        }
        // Some of it stays unworked, as what nobody shows does.
        sheets.value(at(SCRATCH, next(3), next(3)));
        if step % 3 != 0 {
            continue;
        }
        let mut fresh = Book::default();
        for (id, table) in &sheets.tables {
            fresh.set_table(*id, Source::Table(table.clone()));
        }
        fresh.set_today(sheets.today);
        for column in 0..3 {
            for row in 0..3 {
                let place = at(SCRATCH, column, row);
                assert_eq!(
                    sheets.value(place),
                    fresh.value(place),
                    "step {step}, {place:?}"
                );
            }
        }
    }
}
