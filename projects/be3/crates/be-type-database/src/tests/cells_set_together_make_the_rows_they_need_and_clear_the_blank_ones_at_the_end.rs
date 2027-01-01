use super::*;
use crate::database::RowRef;

#[test]
fn cells_set_together_make_the_rows_they_need_and_clear_the_blank_ones_at_the_end() {
    let (name, note, link) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let text = |value: &str| Some(CellValue::Value(DatabaseValue::String(value.to_owned())));
    let mut database = DatabaseContent::default();
    let mut set = |cells: Vec<(usize, Uuid, Option<CellValue>)>| {
        let edit = Database::set_cells(&database, Made::default(), cells, false);
        database.apply(&edit);
        database.root().rows
    };

    let rows = set(vec![
        (0, name, text("a")),
        (2, note, text("c")),
        (2, name, text("b")),
    ]);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[2].values().len(), 2);

    let rows = set(vec![(2, name, None), (2, note, None), (7, note, None)]);
    assert_eq!(rows.len(), 1, "the blank rows at the end go");

    let to = RowRef {
        database: Uuid::new_v4(),
        row: rows[0].id.as_uuid(),
    };
    set(vec![
        (3, link, Some(CellValue::Links(vec![to]))),
        (4, name, text("e")),
    ]);
    let rows = set(vec![(4, name, None)]);
    assert_eq!(
        rows.len(),
        4,
        "a row that only links to another is not blank"
    );
}
