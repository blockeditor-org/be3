use super::*;
use crate::database::{DatabaseRow, RowRef};

#[test]
fn a_value_left_in_a_relation_is_shown_until_it_links_to_a_row() {
    let mut database = DatabaseContent::default();
    let (field, added) = Database::add_field("Project", DatabaseFieldType::Relation);
    database.apply(&added);
    let words = CellValue::Value(DatabaseValue::String("Launch".to_owned()));
    let mut set = |cell: CellValue| {
        let edit = Database::set_cell(&database, Made::default(), 0, field, Some(cell));
        database.apply(&edit);
        let held = database.root();
        let row: &DatabaseRow = &held.rows[0];
        (row.cell(&held.fields()[0]), row.values().len())
    };
    assert_eq!(set(words.clone()).0, Some(words));

    let links = CellValue::Links(vec![RowRef {
        database: Uuid::new_v4(),
        row: Uuid::new_v4(),
    }]);
    assert_eq!(set(links.clone()), (Some(links), 0), "the text goes");
}
