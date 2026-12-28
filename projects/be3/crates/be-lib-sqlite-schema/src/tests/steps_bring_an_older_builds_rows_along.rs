use super::*;

#[test]
fn steps_bring_an_older_builds_rows_along() {
    let connection = noted();
    PAGES.prepare(&connection).unwrap();
    let note = connection.query_row(
        "SELECT name, title, text FROM notes JOIN people ON people.id = author",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    );
    let whole = ["Ada", "Plans", "Buy a boat"].map(str::to_owned);
    assert_eq!(<[String; 3]>::from(note.unwrap()), whole);
    let after = dump(&connection);
    PAGES.prepare(&connection).unwrap();
    assert_eq!(dump(&connection), after, "a step ran twice");

    // Foreign keys are enforced again, and name the tables as they are now.
    let nobody = connection.execute("INSERT INTO notes VALUES (2, 7, 'a', 'b')", []);
    assert!(nobody.is_err());
    connection.execute("DELETE FROM people", []).unwrap();
    let left = connection.query_row("SELECT count(*) FROM notes", [], |row| row.get(0));
    assert_eq!(left, Ok(0));

    // A new one is made whole: its steps would find nothing to change.
    let new = Connection::open_in_memory().unwrap();
    PAGES.prepare(&new).unwrap();
    assert_eq!(number(&new), 2);
}
