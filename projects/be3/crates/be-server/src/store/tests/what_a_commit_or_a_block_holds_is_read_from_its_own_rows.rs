use super::*;

/// What a query of `commit_objects` steps through, as SQLite plans it.
fn steps(connection: &Connection, query: &str) -> String {
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
        .unwrap();
    let parameters = vec![""; statement.parameter_count()];
    let steps: Vec<String> = statement
        .query_map(rusqlite::params_from_iter(parameters), |row| row.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    steps
        .into_iter()
        .find(|step| step.contains("commit_objects"))
        .unwrap()
}

/// A publish and a move cost by what their block holds, not by all the organization does.
#[test]
fn what_a_commit_or_a_block_holds_is_read_from_its_own_rows() {
    let connection = Connection::open_in_memory().unwrap();
    crate::schema::initialize(&connection).unwrap();
    let commit = steps(&connection, super::super::usage::COMMIT_BYTES);
    assert!(
        commit.contains("block_id=? AND commit_id=?"),
        "a commit's bytes: {commit}"
    );
    let block = steps(&connection, super::super::usage::BLOCK_OBJECTS);
    assert!(block.contains("block_id=?"), "a block's objects: {block}");
}
