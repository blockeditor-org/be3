use super::*;

/// See `Database::check`: none is edited, and one is added as the schema changes.
const KEPT: &[&str] = &["
    CREATE TABLE refs (
        server       TEXT NOT NULL,
        account      BLOB NOT NULL,
        organization BLOB NOT NULL,
        kind         INTEGER NOT NULL,
        key          BLOB NOT NULL,
        value        BLOB NOT NULL,
        PRIMARY KEY (server, account, organization, kind, key)
    ) WITHOUT ROWID;
"];

#[test]
fn every_older_database_is_brought_to_the_schema() {
    sqlite::DATABASE.check(KEPT).unwrap();
}
