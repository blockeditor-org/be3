use super::*;

#[test]
fn a_changed_index_is_rebuilt_as_declared() {
    let connection = Connection::open_in_memory().unwrap();
    ensure(
        &connection,
        "CREATE TABLE tags (note TEXT NOT NULL, tag TEXT NOT NULL);
         CREATE UNIQUE INDEX tags_by_tag ON tags (note);",
    )
    .unwrap();

    let plain = "CREATE TABLE tags (note TEXT NOT NULL, tag TEXT NOT NULL);
         CREATE INDEX tags_by_tag ON tags (note, tag);";
    ensure(&connection, plain).unwrap();
    ensure(&connection, plain).unwrap();

    let two = "INSERT INTO tags (note, tag) VALUES ('a', 'x'), ('a', 'y')";
    let put = connection.execute(two, []);
    assert_eq!(put, Ok(2), "the index kept its old definition");
}
