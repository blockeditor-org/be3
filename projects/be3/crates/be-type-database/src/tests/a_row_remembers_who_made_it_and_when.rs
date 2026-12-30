use std::time::Duration;

use super::*;

/// Typing below the last row makes rows, which say who typed there first however they are edited
/// since. One left with nothing else in it is as blank as any, and goes.
#[test]
fn a_row_remembers_who_made_it_and_when() {
    let name = Uuid::new_v4();
    let text = |value: &str| Some(CellValue::Value(DatabaseValue::String(value.to_owned())));
    let [first, second] =
        [1, 2].map(|n| Made::new(Duration::from_secs(n), Some(Uuid::from_u128(n.into()))));
    let empty = DatabaseContent::default();

    let typed = edited(
        &empty,
        [Database::set_cell(
            &empty,
            first.clone(),
            1,
            name,
            text("Ada"),
        )],
    );
    let again = edited(
        &typed,
        [Database::set_cell(
            &typed,
            second.clone(),
            1,
            name,
            text("Bo"),
        )],
    );
    let rows = again.root().rows;
    let made: Vec<_> = rows.iter().map(|row| row.made.clone()).collect();
    assert_eq!(made, [Some(first.clone()), Some(first)]);

    let cleared = edited(&again, [Database::set_cell(&again, second, 1, name, None)]);
    assert!(cleared.root().rows.is_empty());
}
