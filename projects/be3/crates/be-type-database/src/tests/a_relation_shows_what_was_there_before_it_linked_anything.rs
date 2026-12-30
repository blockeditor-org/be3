use super::*;
use crate::database::RowRef;

/// A field that is made a relation keeps what its cells held, as any other change of its type does.
#[test]
fn a_relation_shows_what_was_there_before_it_linked_anything() {
    let (field, add) = Database::add_field("Project", DatabaseFieldType::String);
    let held = CellValue::Value(DatabaseValue::String("Tent".into()));
    let mut table = edited(&DatabaseContent::default(), [add]);
    let filled = Database::set_cell(&table, Made::default(), 0, field, Some(held.clone()));
    let retyped = Database::set_field_type(&table, field, DatabaseFieldType::Relation);
    table = edited(&table, [filled, retyped]);
    let shown = |table: &DatabaseContent| {
        let table = table.root();
        table.rows[0].cell(&table.fields()[0])
    };
    assert_eq!(shown(&table), Some(held));

    let links = CellValue::Links(vec![RowRef::default()]);
    let linked = Database::set_cell(&table, Made::default(), 0, field, Some(links.clone()));
    assert_eq!(shown(&edited(&table, [linked])), Some(links));
}
