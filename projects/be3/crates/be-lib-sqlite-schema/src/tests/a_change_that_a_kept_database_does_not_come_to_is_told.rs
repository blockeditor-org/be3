use super::*;

#[test]
fn a_change_that_a_kept_database_does_not_come_to_is_told() {
    let checked = |schema, kept: &[&str]| {
        let checked = Database { schema, steps: &[] }.check(kept);
        checked.map_err(|error| error.to_string())
    };
    let kept = "CREATE TABLE notes (id TEXT PRIMARY KEY, body TEXT NOT NULL);";
    let ranked = "CREATE TABLE notes (
        id TEXT PRIMARY KEY, body TEXT NOT NULL, rank INTEGER NOT NULL DEFAULT 0
    );";
    checked(kept, &[kept]).unwrap();
    // Changed in place, with no step.
    let retyped = "CREATE TABLE notes (id TEXT PRIMARY KEY, body BLOB NOT NULL);";
    assert!(checked(retyped, &[kept]).is_err());
    // Added in place, which no kept database has yet.
    let error = checked(ranked, &[kept]).unwrap_err();
    assert!(error.contains("lack notes.rank"), "{error}");
    let added = "ALTER TABLE notes ADD COLUMN rank INTEGER NOT NULL DEFAULT 0;";
    checked(ranked, &[kept, added]).unwrap();
}
