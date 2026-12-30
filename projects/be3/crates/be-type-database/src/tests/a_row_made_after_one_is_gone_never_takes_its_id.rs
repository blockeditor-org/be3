use super::*;

/// A link from another database and a short id someone wrote down go on naming a row that is gone,
/// so a row typed in the line it left is another one: removed, blank as its last cell was cleared,
/// or gone as an older version was restored. Two people typing in one line at once make a row each.
#[test]
fn a_row_made_after_one_is_gone_never_takes_its_id() {
    let name = Uuid::new_v4();
    let type_at = |database: &DatabaseContent, row: usize, text: &str| {
        let text = DatabaseValue::String(text.to_owned());
        edited(
            database,
            [Database::set_cell(
                database,
                Made::default(),
                row,
                name,
                Some(text.into()),
            )],
        )
    };
    let mut seen = std::collections::HashSet::new();
    let mut new = |database: &DatabaseContent, index: usize| {
        let row = database.root().rows[index].id;
        assert!(seen.insert(row), "{row} was a row before");
        row
    };
    let empty = DatabaseContent::default();

    let typed = type_at(&empty, 0, "one");
    let one = new(&typed, 0);
    let removed = edited(&typed, [Database::remove_row(one)]);
    let typed = type_at(&removed, 0, "two");
    new(&typed, 0);
    let cleared = edited(
        &typed,
        [Database::set_cell(&typed, Made::default(), 0, name, None)],
    );
    assert!(cleared.root().rows.is_empty());
    new(&type_at(&cleared, 0, "three"), 0);
    new(&type_at(&empty, 0, "an older version restored"), 0);

    let [ours, theirs] = ["ours", "theirs"].map(|text| type_at(&empty, 0, text));
    let (both, conflicts) = merged(&empty, &ours, &theirs);
    assert_eq!(conflicts, 0);
    assert_eq!(both.root().rows.len(), 2);
    new(&both, 0);
    new(&both, 1);
}
