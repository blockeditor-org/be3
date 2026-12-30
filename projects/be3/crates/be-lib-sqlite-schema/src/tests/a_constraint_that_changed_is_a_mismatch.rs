use super::*;

/// Nothing adds a constraint in place, nor does a column added bring those it is declared with: a
/// database left without one that a new one has would be another database from then on.
#[test]
fn a_constraint_that_changed_is_a_mismatch() {
    const PARENTS: &str = "CREATE TABLE parents (id TEXT PRIMARY KEY);";
    const FIRST: &str = "
        CREATE TABLE parents (id TEXT PRIMARY KEY);
        CREATE TABLE notes (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')), -- CHECK (nothing)
            place INTEGER NOT NULL UNIQUE,
            parent TEXT REFERENCES parents (id)
        );
    ";
    let connection = Connection::open_in_memory().unwrap();
    ensure(&connection, FIRST).unwrap();
    ensure(&connection, FIRST).unwrap();
    // Said otherwise, it is the same.
    const SAID_OTHERWISE: &str = "
        CREATE TABLE parents (id TEXT PRIMARY KEY);
        CREATE TABLE notes (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL check(\"Kind\" in('a','b)')),
            place INTEGER NOT NULL,
            parent TEXT,
            UNIQUE (place), FOREIGN KEY (parent) REFERENCES parents (id)
        );
    ";
    ensure(&connection, SAID_OTHERWISE).unwrap();

    let left = dump(&connection);
    let columns = "id TEXT PRIMARY KEY, ";
    for changed in [
        "kind TEXT NOT NULL, place INTEGER NOT NULL UNIQUE, parent TEXT REFERENCES parents (id)",
        "kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')), place INTEGER NOT NULL,
         parent TEXT REFERENCES parents (id)",
        "kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')), place INTEGER NOT NULL UNIQUE,
         parent TEXT REFERENCES parents (id) ON DELETE CASCADE",
        "kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')), place INTEGER NOT NULL UNIQUE,
         parent TEXT REFERENCES parents (id), owner TEXT REFERENCES parents (id)",
        "kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')) COLLATE NOCASE,
         place INTEGER NOT NULL UNIQUE, parent TEXT REFERENCES parents (id)",
        "kind TEXT NOT NULL CHECK (kind IN ('a', 'b)')), place INTEGER NOT NULL UNIQUE,
         parent TEXT REFERENCES parents (id)) STRICT; CREATE TABLE more (id TEXT",
    ] {
        let schema = format!("{PARENTS} CREATE TABLE notes ({columns}{changed});");
        let error = ensure(&connection, schema.leak()).unwrap_err();
        let SchemaError::Mismatch(problems) = &error else {
            panic!("{error}");
        };
        assert!(
            problems.contains(&"notes has other constraints".to_owned()),
            "{changed}: {problems:?}"
        );
        assert_eq!(dump(&connection), left);
    }
}
