use std::time::Duration;

use super::*;
use crate::database::{DatabaseRow, Inverse, RowRef};

/// Of two people who fill a blank row at once the first made it, a link set from the other side
/// fills it too, and one whose first fill was undone after someone else filled it is made by the
/// next to put something in it.
#[test]
fn a_filled_row_says_who_made_it_once_it_is_edited() {
    let [name, note] = [1, 2].map(Uuid::from_u128);
    let [ada, bo] = [1, 2].map(|n| Made::new(Duration::from_secs(n), Some(Uuid::from_u128(9))));
    let (row, add) = Database::add_row(
        Made::default(),
        [(name, DatabaseValue::String("Ada".to_owned()))],
    );
    let mut blank = edited(&DatabaseContent::default(), [add]);
    blank.apply(&Database::set_value(row, name, None));
    blank.apply(&DatabaseRow::MADE.set(row, &None).into());
    let made = |content: &DatabaseContent| content.field(row, DatabaseRow::MADE);
    let fill = |content: &DatabaseContent, field, by: &Made| {
        let held = content.read::<DatabaseRow>(row).expect("the row is there");
        let cell = CellValue::Value(DatabaseValue::String("Ada".to_owned()));
        held.set_cell(row, field, Some(cell), by.clone())
    };

    let (first, second) = (fill(&blank, name, &ada), fill(&blank, note, &bo));
    let step = blank.step(&first).expect("it fills it");
    let mut both = edited(&blank, [first, second]);
    assert_eq!(made(&both), Some(ada.clone()));

    both.apply(&step.undo());
    assert_eq!(made(&both), None);
    let again = fill(&both, name, &bo);
    both.apply(&again);
    assert_eq!(made(&both), Some(bo));

    let links = |targets| {
        let held = blank.read::<DatabaseRow>(row).expect("the row is there");
        held.set_cell(row, name, Some(CellValue::Links(targets)), ada.clone())
    };
    assert_eq!(made(&edited(&blank, [links(Vec::new())])), None);
    let target = RowRef::default();
    assert_eq!(
        made(&edited(&blank, [links(vec![target])])),
        Some(ada.clone())
    );

    for multiple in [false, true] {
        let inverse = Inverse {
            field: name,
            multiple,
            ..Inverse::default()
        };
        let wanted = [RowRef {
            database: inverse.source,
            row: row.as_uuid(),
        }];
        let edit = inverse.edits(target, &wanted, &ada, |row| blank.read(row));
        assert_eq!(made(&edited(&blank, [edit])), Some(ada.clone()));
    }
}
