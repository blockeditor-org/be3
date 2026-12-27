use super::*;
use crate::database::RowRef;

#[test]
fn deleting_a_row_clears_every_link_to_it_and_no_other() {
    let id = Uuid::from_u128(1);
    let (blocks, parent) = (Uuid::from_u128(2), Uuid::from_u128(3));
    let row = || Database::add_row([]);
    let ((gone, add_gone), (other, add_other)) = (row(), row());
    let ((linking, add_linking), (child, add_child)) = (row(), row());
    let to = |row: ObjectId| RowRef {
        database: id,
        row: row.as_uuid(),
    };
    let single = |row: ObjectId| DatabaseValue::Relation(to(row));
    let elsewhere = RowRef {
        database: Uuid::from_u128(9),
        row: gone.as_uuid(),
    };
    let before = edited(
        &DatabaseContent::default(),
        [
            add_gone,
            add_other,
            add_linking,
            add_child,
            Database::link(gone, blocks, to(gone)),
            Database::link(linking, blocks, to(gone)),
            Database::link(linking, blocks, to(other)),
            Database::link(linking, blocks, elsewhere),
            Database::set_value(child, parent, Some(&single(gone))),
            Database::set_value(linking, parent, Some(&single(other))),
            Database::set_value(other, parent, Some(&single(other))),
        ],
    );

    let after = edited(&before, [Database::remove_row_and_links(&before, id, gone)]);

    let expected = edited(
        &before,
        [
            Database::unlink(linking, blocks, to(gone)),
            Database::set_value(child, parent, None),
            Database::remove_row(gone),
        ],
    );
    assert!(after == expected);
    let rows = after.root().rows;
    let links = rows.get(linking).unwrap().links_of(blocks);
    assert_eq!(links.len(), 2);
    assert!(links.contains(&to(other)) && links.contains(&elsewhere));
    assert_eq!(rows.get(child).unwrap().value(parent), None);
    assert_eq!(
        rows.get(linking).unwrap().value(parent),
        Some(&single(other))
    );
    assert_eq!(rows.get(other).unwrap().value(parent), Some(&single(other)));
}
