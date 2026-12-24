use super::*;

/// The journal's file stays between a guest's commits, so what it holds of an earlier one must
/// not undo a later one, and what it holds of one cut short must.
#[test]
fn a_guests_database_killed_in_a_commit_opens_as_the_one_before_left_it() {
    let directory = std::env::temp_dir().join(format!("be-sqlite-killed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    // What a process killed now leaves on disk, opened again.
    let killed = |name: &str| {
        let left = directory.join(name);
        std::fs::create_dir_all(&left).unwrap();
        for file in ["guest.sqlite", "guest.sqlite-journal"] {
            std::fs::copy(directory.join(file), left.join(file)).unwrap();
        }
        let again = open_alone(left.join("guest.sqlite")).unwrap();
        let sound: String = again
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sound, "ok");
        again
            .query_row(
                "SELECT min(body), max(body), count(*) FROM notes",
                [],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get(2)?)),
            )
            .unwrap()
    };
    std::fs::create_dir_all(&directory).unwrap();
    let guest = open_alone(directory.join("guest.sqlite")).unwrap();
    guest
        .execute_batch(
            "PRAGMA cache_size = 4;
             CREATE TABLE notes (id INTEGER PRIMARY KEY, body INTEGER, filler TEXT);
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO notes SELECT i, 1, hex(randomblob(200)) FROM n;
             UPDATE notes SET body = 2;",
        )
        .unwrap();
    assert_eq!(killed("between"), (2, 2, 2000_i64));

    let before = std::fs::read(directory.join("guest.sqlite")).unwrap();
    guest
        .execute_batch("BEGIN; UPDATE notes SET body = 3;")
        .unwrap();
    let during = std::fs::read(directory.join("guest.sqlite")).unwrap();
    assert!(before != during, "the commit has begun to reach the file");
    assert_eq!(killed("during"), (2, 2, 2000));

    guest.execute_batch("COMMIT").unwrap();
    assert_eq!(killed("after"), (3, 3, 2000));
    drop(guest);
    std::fs::remove_dir_all(&directory).unwrap();
}
