use super::*;

/// Whether it tells by its number, or by a table or column added in place.
#[test]
fn a_newer_builds_database_is_left_as_it_is() {
    let refused = |build: &Database, connection: &Connection| {
        let left = dump(connection);
        let error = build.prepare(connection).unwrap_err();
        assert!(matches!(error, SchemaError::Newer(_)), "{error}");
        assert_eq!(dump(connection), left);
    };
    let connection = noted();
    PAGES.prepare(&connection).unwrap();
    refused(&NOTES, &connection);
    refused(&PEOPLE, &connection);

    for added in [
        "CREATE TABLE tags (note INTEGER NOT NULL)",
        "ALTER TABLE notes ADD COLUMN pinned INTEGER",
    ] {
        let connection = noted();
        connection.execute_batch(added).unwrap();
        refused(&NOTES, &connection);
    }
}
