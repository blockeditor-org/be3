use super::*;

#[test]
fn a_column_is_this_row_or_all_as_its_function_takes_it() {
    let sheets = Sheets::sample();
    use be_type_database::formula::FormulaRows::{All, This};
    for (typed, rows) in [
        ("Each", vec![This]),
        ("SUM(Each) - Each", vec![All, This]),
        ("SUM(Each * (Seats + 1), Each)", vec![All, All, All]),
        ("SUM(IF(Keep, Each, 0))", vec![All, All]),
        ("SUMIF(Category, Category, Each)", vec![All, This, All]),
        ("SUM(COUNTIF(Category, UNKNOWN(Each)))", vec![All, This]),
        (
            "LOOKUP(Item, Item, Each, Seats)",
            vec![This, All, All, This],
        ),
        ("SUM (ROUND(Each, Seats), Each)", vec![All, All, All]),
        ("UNKNOWN(Each)", vec![This]),
        ("Budget.Budget", vec![All]),
    ] {
        let pieces = sheets.read(COSTS, typed).pieces;
        let columns = pieces.iter().filter_map(|piece| match piece {
            FormulaPiece::Column(column) => Some(column.rows),
            _ => None,
        });
        assert_eq!(columns.collect::<Vec<_>>(), rows, "{typed}");
    }
}
