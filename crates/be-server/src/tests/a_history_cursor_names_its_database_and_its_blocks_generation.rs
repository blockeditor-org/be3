use be_block_commit::CommitId;
use be_block_store::Hash;
use uuid::Uuid;

/// A history cursor holds for its own block's changes alone: it counts only them, so another
/// block's changes, in this organization or another, leave it as it was; and it names the
/// database and the block's generation, so one of another block, of the block before it was
/// forgotten and made again, or of the database before a restore, finds nothing to go on.
#[test]
fn a_history_cursor_names_its_database_and_its_blocks_generation() {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    crate::schema::initialize(&connection).unwrap();
    let (organization, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let (block, neighbour) = (Uuid::from_u128(10), Uuid::from_u128(11));
    let commit = |n: u8| CommitId::from_hash(Hash::of(&[n]));
    let note = |organization: Uuid, block: Uuid, n: u8| {
        crate::blocks::note_history_change(
            &connection,
            &organization.to_string(),
            block,
            commit(n),
            false,
        )
        .unwrap()
    };
    let count =
        |block: Uuid| crate::blocks::history_count(&connection, organization, block).unwrap();
    for n in 0..3 {
        note(organization, block, n);
    }
    let cursor = count(block).cursor();
    assert_eq!(count(block).after(&cursor), Some(3));

    note(organization, neighbour, 3);
    note(other, block, 4);
    assert_eq!(
        count(block).cursor(),
        cursor,
        "only the block's own changes move its cursor"
    );
    assert_eq!(
        count(neighbour).after(&cursor),
        None,
        "another block's cursor names nothing here"
    );

    for table in crate::blocks::BLOCK_ROWS {
        connection
            .execute(
                &format!("DELETE FROM {table} WHERE block_id = ?1"),
                [block.to_string()],
            )
            .unwrap();
    }
    for n in 5..9 {
        note(organization, block, n);
    }
    assert_eq!(
        count(block).after(&cursor),
        None,
        "made again under its id, the block names none of its old changes"
    );

    let cursor = count(block).cursor();
    connection
        .execute("UPDATE database_instance SET id = randomblob(16)", [])
        .unwrap();
    assert_eq!(
        count(block).after(&cursor),
        None,
        "a restored database names none of its old cursors"
    );
}
