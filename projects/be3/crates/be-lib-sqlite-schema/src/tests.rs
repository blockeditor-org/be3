use super::*;

mod a_backup_keeps_the_number_of_the_steps_it_had;
mod a_change_that_a_kept_database_does_not_come_to_is_told;
mod a_changed_index_is_rebuilt_as_declared;
mod a_column_that_changed_or_cannot_be_added_is_a_mismatch;
mod a_constraint_that_changed_is_a_mismatch;
mod a_corrupt_file_is_no_steps_fault;
mod a_guests_database_killed_in_a_commit_opens_as_the_one_before_left_it;
mod a_new_table_index_and_defaulted_column_are_added_in_place;
mod a_newer_builds_database_is_left_as_it_is;
mod a_step_finds_what_was_added_in_place_before_it;
mod a_unique_index_is_not_added_to_a_table_that_is_there;
mod steps_bring_an_older_builds_rows_along;
mod steps_checked_lead_to_what_a_new_database_has;
mod steps_cut_short_or_failing_leave_the_database_as_it_was;
mod wal_refuses_rather_than_spins_while_a_reader_holds_the_old_journal;
mod wal_waits_out_another_connection_writing_the_new_database;

/// Opens a database as a build does whose changes were all added in place.
fn ensure(connection: &Connection, schema: &'static str) -> Result<(), SchemaError> {
    let steps = &[];
    Database { schema, steps }.prepare(connection)
}

/// A build that keeps notes, each of an author.
const NOTES: Database = Database {
    schema: "
        CREATE TABLE authors (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            author INTEGER NOT NULL REFERENCES authors (id) ON DELETE CASCADE,
            body TEXT NOT NULL
        );
    ",
    steps: &[],
};

/// The build after it: authors are people, and a note's body is its title and its text.
const PAGES: Database = Database {
    schema: "
        CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            author INTEGER NOT NULL REFERENCES people (id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            text TEXT NOT NULL
        );
    ",
    steps: &[
        Step {
            before: NOTES.schema,
            run: Run::Sql("ALTER TABLE authors RENAME TO people"),
        },
        Step {
            before: PEOPLE.schema,
            run: Run::Rust(split_notes),
        },
    ],
};

/// The one between them, which had only the first of those steps.
const PEOPLE: Database = Database {
    schema: "
        CREATE TABLE people (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
        CREATE TABLE notes (
            id INTEGER PRIMARY KEY,
            author INTEGER NOT NULL REFERENCES people (id) ON DELETE CASCADE,
            body TEXT NOT NULL
        );
    ",
    steps: &[Step {
        before: NOTES.schema,
        run: Run::Sql("ALTER TABLE authors RENAME TO people"),
    }],
};

fn split_notes(connection: &Connection) -> Result<(), StepError> {
    connection.execute_batch(
        "CREATE TABLE split (
            id INTEGER PRIMARY KEY,
            author INTEGER NOT NULL REFERENCES people (id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            text TEXT NOT NULL
        )",
    )?;
    let mut old = connection.prepare("SELECT id, author, body FROM notes")?;
    let mut rows = old.query([])?;
    while let Some(row) = rows.next()? {
        let body: String = row.get(2)?;
        let (title, text) = body.split_once('\n').ok_or("a note has no title")?;
        connection.execute(
            "INSERT INTO split VALUES (?1, ?2, ?3, ?4)",
            (row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, title, text),
        )?;
    }
    drop(rows);
    drop(old);
    connection.execute_batch("DROP TABLE notes; ALTER TABLE split RENAME TO notes")?;
    Ok(())
}

/// A database of `NOTES`, with a note of two lines.
fn noted() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    NOTES.prepare(&connection).unwrap();
    connection
        .execute_batch(
            "INSERT INTO authors VALUES (1, 'Ada');
             INSERT INTO notes VALUES (1, 1, 'Plans\nBuy a boat');",
        )
        .unwrap();
    connection
}

fn number(connection: &Connection) -> i64 {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

/// The whole database: what it declares, holds and its number.
fn dump(connection: &Connection) -> Vec<String> {
    let mut all = vec![number(connection).to_string()];
    let tables = objects(connection).unwrap();
    for (name, object) in &tables {
        all.push(object.sql.clone());
        if object.kind == "table" {
            let mut rows = connection
                .prepare(&format!("SELECT * FROM {name}"))
                .unwrap();
            let width = rows.column_count();
            let read = rows.query_map([], |row| {
                (0..width)
                    .map(|at| row.get(at))
                    .collect::<rusqlite::Result<Vec<rusqlite::types::Value>>>()
            });
            all.extend(read.unwrap().map(|row| format!("{:?}", row.unwrap())));
        }
    }
    all
}

const FIRST: &str = "
    CREATE TABLE notes (id TEXT PRIMARY KEY, body TEXT NOT NULL);
";
