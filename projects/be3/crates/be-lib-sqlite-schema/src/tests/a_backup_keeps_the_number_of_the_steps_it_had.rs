use super::*;

/// A backup made with `VACUUM INTO` is of the build that made it, so a later one runs the steps
/// after it on what it restores.
#[test]
fn a_backup_keeps_the_number_of_the_steps_it_had() {
    let path = std::env::temp_dir().join(format!("be-sqlite-backup-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let halfway = Database {
        schema: "
            CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
            CREATE TABLE notes (
                id INTEGER PRIMARY KEY,
                author INTEGER NOT NULL REFERENCES people (id) ON DELETE CASCADE,
                body TEXT NOT NULL
            );
        ",
        steps: &PAGES.steps[..1],
    };
    let connection = noted();
    halfway.prepare(&connection).unwrap();
    connection
        .execute("VACUUM INTO ?1", [path.to_string_lossy()])
        .unwrap();

    let restored = open(&path).unwrap();
    assert_eq!(number(&restored), 1);
    PAGES.prepare(&restored).unwrap();
    PAGES.prepare(&connection).unwrap();
    assert_eq!(dump(&restored), dump(&connection));
    drop(restored);
    std::fs::remove_file(&path).unwrap();
}
