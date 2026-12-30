use std::time::Duration;

use super::*;

/// Whoever first typed in a row made it, however it is edited since: a blank one above the row
/// typed in says nothing until it is filled. One left with nothing else in it is as blank as any,
/// and goes.
#[test]
fn a_row_remembers_who_made_it_and_when() {
    let name = Uuid::new_v4();
    let [first, second] =
        [1, 2].map(|n| Made::new(Duration::from_secs(n), Some(Uuid::from_u128(n.into()))));
    let set = |content: &DatabaseContent, made: &Made, row, text: Option<&str>| {
        let cell = text.map(|text| CellValue::Value(DatabaseValue::String(text.to_owned())));
        let edit = Database::set_cell(content, made.clone(), row, name, cell);
        edited(content, [edit])
    };
    let made = |content: &DatabaseContent| {
        let rows = content.root().rows;
        rows.iter().map(|row| row.made.clone()).collect::<Vec<_>>()
    };

    let typed = set(&DatabaseContent::default(), &first, 1, Some("Ada"));
    assert_eq!(made(&typed), [None, Some(first.clone())]);
    let filled = set(&typed, &second, 0, Some("Bo"));
    let again = set(&filled, &second, 1, Some("Cy"));
    assert_eq!(made(&again), [Some(second.clone()), Some(first)]);

    let cleared = set(&again, &second, 1, None);
    assert_eq!(made(&cleared), [Some(second.clone())]);
    assert!(set(&cleared, &second, 0, None).root().rows.is_empty());
}
