use super::*;
use crate::database::{DatabaseRow, RowRef};

#[test]
fn a_link_set_twice_at_once_shows_the_first_and_drops_the_other_as_it_goes() {
    let (parent, add_parent) = DatabaseSchema::add_field("Parent", DatabaseFieldType::Relation);
    let schema = edited(&DatabaseSchemaContent::default(), [add_parent]).root();
    let field = &schema.fields()[0];
    let [one, two, three] = [1, 2, 3].map(|row| RowRef {
        database: Uuid::from_u128(9),
        row: Uuid::from_u128(row),
    });
    let (row, add) = Database::add_row::<CellValue>(Made::default(), []);
    let base = edited(&DatabaseContent::default(), [add]);
    let set = |content: &DatabaseContent, link: RowRef| {
        let held = content.read::<DatabaseRow>(row).unwrap();
        edited(
            content,
            [held.set_cell(
                row,
                parent,
                Some(CellValue::Links(vec![link])),
                Made::default(),
            )],
        )
    };
    let shown = |content: &DatabaseContent| {
        let row = content.read::<DatabaseRow>(row).unwrap();
        (row.cell(field), row.links.iter().count())
    };

    let (both, _) = merged(&base, &set(&base, two), &set(&base, one));
    assert_eq!(shown(&both), (Some(CellValue::Links(vec![one])), 2));

    // The other does not come up as the row shown is deleted, whose own link goes alone.
    let fields = schema.fields();
    let removed = |gone: RowRef| {
        let gone = ObjectId::from_uuid(gone.row);
        let edit = Database::remove_row_and_links(&both, Uuid::from_u128(9), &fields, gone);
        shown(&edited(&both, [edit]))
    };
    assert_eq!(removed(one), (None, 0));
    assert_eq!(removed(two), (Some(CellValue::Links(vec![one])), 1));

    let again = set(&both, three);
    assert_eq!(shown(&again), (Some(CellValue::Links(vec![three])), 1));
}
