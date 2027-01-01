use super::*;

#[test]
fn what_a_formula_would_come_to_is_told_before_it_is_kept() {
    let mut sheets = Sheets::sample();
    let mut tried = |place: Place, text: &str| {
        let formula = sheets.read(place.table, text);
        sheets.book.tried(place, &formula)
    };
    let seats = at(COSTS, 3, 1);
    assert_eq!(told(&tried(seats, "Each * 2 + SUM(Each)")), "1646");
    assert_eq!(tried(seats, "Seats"), Value::Error(Error::Loop));
    assert_eq!(tried(seats, "SUM(Seats)"), Value::Error(Error::Loop));
    // By way of the column that is worked out from it, and of another table.
    assert_eq!(tried(seats, "E2"), Value::Error(Error::Loop));
    assert_eq!(tried(seats, "SUM(Budget.Left)"), Value::Error(Error::Loop));
    assert_eq!(told(&tried(seats, "E1")), "324");

    let new = Place {
        row: Uuid::from_u128(1),
        ..seats
    };
    assert_eq!(told(&tried(new, "Each + 1")), "1");
    assert_eq!(told(&tried(new, "SUM(Each)")), "1608");

    // Nothing of it is kept.
    assert_eq!(sheets.told(seats), "2");
    assert_eq!(sheets.told(at(COSTS, 4, 1)), "38");
}
