use super::*;

#[test]
fn only_what_depends_on_a_change_is_worked_out_again() {
    let mut sheets = Sheets::sample();
    for (table, columns, rows) in [(COSTS, 7, 4), (BUDGET, 4, 3)] {
        for column in 0..columns {
            for row in 0..rows {
                sheets.value(at(table, column, row));
            }
        }
    }
    let sorted = |mut places: Vec<Place>| {
        places.sort_by_key(|place| (place.table, place.column.id(), place.row));
        places
    };
    assert_eq!(sheets.put(at(COSTS, 0, 0), "Another name"), []);
    let budget = |row: usize| [at(BUDGET, 2, row), at(BUDGET, 3, row)];
    let all_of_budget = [0, 1, 2].map(|row| at(BUDGET, 2, row));
    let all_left = [0, 1, 2].map(|row| at(BUDGET, 3, row));
    let changed = sheets.put(at(COSTS, 2, 1), "20");
    let expected = [&[at(COSTS, 4, 1)][..], &all_of_budget, &all_left].concat();
    assert_eq!(sorted(changed), expected);
    // None of it was worked out since, so nothing more stops holding.
    assert_eq!(sheets.put(at(COSTS, 2, 1), "21"), []);
    assert_eq!(sheets.told(at(BUDGET, 3, 0)), "9608");
    assert_eq!(sheets.put(at(BUDGET, 1, 0), "15000"), [budget(0)[1]]);
    assert_eq!(sheets.told(at(BUDGET, 3, 0)), "10608");
}
