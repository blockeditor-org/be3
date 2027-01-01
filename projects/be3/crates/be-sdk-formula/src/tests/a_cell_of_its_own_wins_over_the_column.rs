use super::*;

#[test]
fn a_cell_of_its_own_wins_over_the_column() {
    let mut sheets = Sheets::sample();
    assert_eq!(sheets.told(at(COSTS, 4, 1)), "38");
    sheets.put(at(COSTS, 4, 1), "40");
    assert_eq!(sheets.told(at(COSTS, 4, 1)), "40");
    sheets.put(at(COSTS, 4, 1), "=Each * 3");
    assert_eq!(sheets.told(at(COSTS, 4, 1)), "57");
    assert_eq!(sheets.told(at(BUDGET, 2, 0)), "4572");
    sheets.put(at(COSTS, 4, 1), "");
    assert_eq!(sheets.told(at(COSTS, 4, 1)), "38");
}
