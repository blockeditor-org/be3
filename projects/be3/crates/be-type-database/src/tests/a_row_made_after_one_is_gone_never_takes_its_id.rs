use super::*;
use be_block_content::Undo;

/// A link from another database and a short id someone wrote down go on naming a row that is gone,
/// so a row typed in the line it left is another one: removed, blank as its last cell was cleared,
/// or undone, and whether or not others made rows at the same time.
#[test]
fn a_row_made_after_one_is_gone_never_takes_its_id() {
    let name = Uuid::new_v4();
    let type_at = |database: &DatabaseContent, row: usize, text: &str| {
        let text = DatabaseValue::String(text.to_owned());
        Database::set_cell(database, row, name, Some(text))
    };
    let mut database = DatabaseContent::default();
    let mut seen = std::collections::HashSet::new();
    let mut new = |database: &DatabaseContent| {
        for row in database.root().rows.iter() {
            assert!(seen.insert(row.id), "{} was a row before", row.id);
        }
    };

    database = edited(&database, [type_at(&database, 0, "one")]);
    new(&database);
    let one = database.root().rows[0].id;
    database = edited(&database, [Database::remove_row(one)]);

    database = edited(&database, [type_at(&database, 0, "two")]);
    new(&database);
    database = edited(&database, [Database::set_cell(&database, 0, name, None)]);
    assert!(database.root().rows.is_empty());

    let typed = type_at(&database, 0, "undone");
    let step = database.step(&typed).expect("it makes a row");
    database = edited(&database, [typed]);
    new(&database);
    let undone = database.revert(&step);
    database = edited(&database, undone);
    assert!(database.root().rows.is_empty());

    let both = [
        type_at(&database, 2, "three"),
        type_at(&database, 0, "four"),
    ];
    database = edited(&database, both);
    assert_eq!(database.root().rows.len(), 3);
    new(&database);
    let rows: Vec<ObjectId> = database.root().rows.iter().map(|row| row.id).collect();
    database = edited(&database, rows.into_iter().map(Database::remove_row));

    database = edited(&database, [type_at(&database, 3, "five")]);
    assert_eq!(database.root().rows.len(), 4);
    new(&database);
}
