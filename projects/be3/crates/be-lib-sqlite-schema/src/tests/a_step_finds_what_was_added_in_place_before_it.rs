use super::*;

/// A column was added in place and a later step reads it. A database of the build before the
/// addition, which has the same number, is given the column before the step runs.
#[test]
fn a_step_finds_what_was_added_in_place_before_it() {
    const PINNED: &str = "
        CREATE TABLE notes (id TEXT PRIMARY KEY, body TEXT NOT NULL, pinned INTEGER NOT NULL DEFAULT 0);
    ";
    let connection = Connection::open_in_memory().unwrap();
    ensure(&connection, FIRST).unwrap();
    connection
        .execute("INSERT INTO notes VALUES ('a', 'kept')", [])
        .unwrap();
    let ranked = Database {
        schema: "
            CREATE TABLE notes (id TEXT PRIMARY KEY, body TEXT NOT NULL, rank INTEGER NOT NULL);
        ",
        steps: &[Step {
            before: PINNED,
            run: Run::Sql(
                "CREATE TABLE ranked (id TEXT PRIMARY KEY, body TEXT NOT NULL, rank INTEGER NOT NULL);
                 INSERT INTO ranked SELECT id, body, 1 - pinned FROM notes;
                 DROP TABLE notes;
                 ALTER TABLE ranked RENAME TO notes",
            ),
        }],
    };
    ranked.check(&[]).unwrap();
    ranked.prepare(&connection).unwrap();
    let rank = connection.query_row("SELECT rank FROM notes", [], |row| row.get(0));
    assert_eq!(rank, Ok(1));
}
