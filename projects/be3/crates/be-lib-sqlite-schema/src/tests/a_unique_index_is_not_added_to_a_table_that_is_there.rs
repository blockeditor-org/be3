use super::*;

/// Its rows may have two of a kind, so it would open where they have not, and only there.
#[test]
fn a_unique_index_is_not_added_to_a_table_that_is_there() {
    const NOTES: &str = "CREATE TABLE notes (id TEXT PRIMARY KEY, name TEXT);";
    let made = |rest: &str| -> &'static str { format!("{NOTES} {rest}").leak() };
    let connection = Connection::open_in_memory().unwrap();
    ensure(&connection, NOTES).unwrap();
    let unique = made("CREATE UNIQUE INDEX by_name ON notes (name);");
    for declared in ["", "CREATE INDEX by_name ON notes (name);"] {
        ensure(&connection, made(declared)).unwrap();
        let left = dump(&connection);
        assert!(matches!(
            ensure(&connection, unique),
            Err(SchemaError::Mismatch(_))
        ));
        assert_eq!(dump(&connection), left);
    }

    let new = Connection::open_in_memory().unwrap();
    ensure(&new, unique).unwrap();
    let spaced = made("CREATE UNIQUE  INDEX by_name /* a name is one's own */ ON notes (name);");
    ensure(&new, spaced).unwrap();
}
