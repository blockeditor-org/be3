use std::{collections::BTreeMap, error::Error, fmt};

use rusqlite::Connection;

#[derive(Debug)]
pub enum SchemaError {
    Database(rusqlite::Error),
    Mismatch(Vec<String>),
}

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "{error}"),
            Self::Mismatch(problems) => write!(
                formatter,
                "the database was made by an incompatible build: {}",
                problems.join("; ")
            ),
        }
    }
}

impl Error for SchemaError {}

impl From<rusqlite::Error> for SchemaError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

#[derive(PartialEq)]
struct Column {
    kind: String,
    not_null: bool,
    default: Option<String>,
    primary_key: i64,
}

struct Object {
    kind: String,
    table: String,
    sql: String,
}

/// How long a connection waits for another connection to the same database to release its
/// lock before failing with `SQLITE_BUSY`.
pub const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The bytes of a guest's rollback journal that stay on disk between commits.
#[cfg(any(target_os = "wasi", test))]
const JOURNAL_KEPT: i64 = 1 << 20;

/// Opens the database at `path`, waiting up to `BUSY_TIMEOUT` on other connections to it.
pub fn open(path: impl AsRef<std::path::Path>) -> rusqlite::Result<Connection> {
    #[cfg(target_os = "wasi")]
    let connection = open_alone(path)?;
    #[cfg(not(target_os = "wasi"))]
    let connection = Connection::open(path)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

/// Opens a guest's database, whose files no one else has. SQLite leaves WAL out of a wasm build,
/// so each commit goes through a rollback journal: holding the database keeps that journal's file
/// and the pages read, rather than making, deleting and reading them again at every commit.
#[cfg(any(target_os = "wasi", test))]
fn open_alone(path: impl AsRef<std::path::Path>) -> rusqlite::Result<Connection> {
    let flags = rusqlite::OpenFlags::default();
    let connection = Connection::open_with_flags_and_vfs(path, flags, "unix-none")?;
    connection.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    // Kept, the file would stay as long as the largest commit made it.
    connection.pragma_update(None, "journal_size_limit", JOURNAL_KEPT)?;
    Ok(connection)
}

/// Puts the database in WAL mode, which it keeps. Of two connections switching one new database
/// at once, the second fails at once with `SQLITE_BUSY`: it holds a read lock while the first
/// holds the write lock, so SQLite never runs its busy handler (that could deadlock). That one
/// then waits for the first's switch to end by taking the write lock with nothing held, which
/// waits out the busy timeout (`BEGIN IMMEDIATE`), and finds the database in WAL mode already.
/// It tries once more only: the write lock coexists with another connection's plain read, which
/// the switch must also wait out (a reader of a rollback-mode database, such as an older build or
/// the sqlite3 shell), so a switch still refused then answers `SQLITE_BUSY` rather than spin.
pub fn use_wal(connection: &Connection) -> rusqlite::Result<()> {
    match connection.pragma_update(None, "journal_mode", "WAL") {
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.code == rusqlite::ErrorCode::DatabaseBusy =>
        {
            connection.execute_batch("BEGIN IMMEDIATE; ROLLBACK")?;
            connection.pragma_update(None, "journal_mode", "WAL")
        }
        switched => switched,
    }
}

/// Deletes the database at `path`, which nothing has open, with what SQLite keeps beside it.
pub fn delete(path: &std::path::Path) -> std::io::Result<()> {
    for stale in ["", "-wal", "-shm", "-journal"] {
        let mut file = path.as_os_str().to_owned();
        file.push(stale);
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// Begins a transaction that may write, taking the write lock up front. A deferred
/// transaction that reads and then writes fails at once with `SQLITE_BUSY` while another
/// connection holds the lock, since SQLite never runs the busy handler for a read upgrading to
/// a write; this one waits out the connection's busy timeout (`BUSY_TIMEOUT` from `open`).
///
/// Begun inside a transaction already open on the connection (several writes made as one, as
/// be-server applies a batch), it is a savepoint of it: committing it keeps its changes in the
/// outer transaction, and dropping it uncommitted rolls back only its own.
pub fn write_transaction(connection: &Connection) -> rusqlite::Result<WriteTransaction<'_>> {
    let nested = !connection.is_autocommit();
    connection.execute_batch(match nested {
        true => "SAVEPOINT be_write",
        false => "BEGIN IMMEDIATE",
    })?;
    Ok(WriteTransaction {
        connection,
        nested,
        finished: false,
    })
}

/// A transaction `write_transaction` began: rolled back when dropped uncommitted.
pub struct WriteTransaction<'connection> {
    connection: &'connection Connection,
    nested: bool,
    finished: bool,
}

impl WriteTransaction<'_> {
    pub fn commit(mut self) -> rusqlite::Result<()> {
        let committed = self.connection.execute_batch(match self.nested {
            true => "RELEASE be_write",
            false => "COMMIT",
        });
        // One that failed (a full disk) may have left it open, for the next to end up in.
        self.finished = committed.is_ok();
        committed
    }
}

impl std::ops::Deref for WriteTransaction<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.connection
    }
}

impl Drop for WriteTransaction<'_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let _ = self.connection.execute_batch(match self.nested {
            true => "ROLLBACK TO be_write; RELEASE be_write",
            false => "ROLLBACK",
        });
    }
}

/// Adds a missing table, index, or a missing column that has a default, and refuses anything
/// else (a column gone, retyped or unknown), so a schema only grows. Keep `CHECK` off values
/// that may grow (roles, access levels): SQLite rebuilds a table to change one.
pub fn ensure(connection: &Connection, declared: &str) -> Result<(), SchemaError> {
    let wanted = Connection::open_in_memory()?;
    wanted.execute_batch(declared)?;
    // A write transaction, so two connections with a busy timeout opening one new database at
    // once take turns: deferred, both would read no tables and the second to write would fail.
    let transaction = write_transaction(connection)?;
    let existing = objects(&transaction)?;
    let mut problems = Vec::new();
    for (name, object) in objects(&wanted)? {
        let Some(found) = existing.get(&name) else {
            transaction.execute_batch(&object.sql)?;
            continue;
        };
        if found.kind != object.kind || found.table != object.table {
            problems.push(format!("{name} is a {} on {}", found.kind, found.table));
        } else if object.kind == "index" && found.sql != object.sql {
            transaction.execute_batch(&format!("DROP INDEX \"{name}\"; {}", object.sql))?;
        } else if object.kind == "table" {
            add_columns(&transaction, &wanted, &name, &mut problems)?;
        }
    }
    if !problems.is_empty() {
        return Err(SchemaError::Mismatch(problems));
    }
    transaction.commit()?;
    Ok(())
}

fn objects(connection: &Connection) -> Result<BTreeMap<String, Object>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT type, name, tbl_name, sql FROM sqlite_master
         WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%'",
    )?;
    statement
        .query_map([], |row| {
            Ok((
                row.get(1)?,
                Object {
                    kind: row.get(0)?,
                    table: row.get(2)?,
                    sql: row.get(3)?,
                },
            ))
        })?
        .collect()
}

fn columns(
    connection: &Connection,
    table: &str,
) -> Result<BTreeMap<String, Column>, rusqlite::Error> {
    let mut statement = connection
        .prepare("SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info(?1)")?;
    statement
        .query_map([table], |row| {
            Ok((
                row.get(0)?,
                Column {
                    kind: row.get(1)?,
                    not_null: row.get(2)?,
                    default: row.get(3)?,
                    primary_key: row.get(4)?,
                },
            ))
        })?
        .collect()
}

fn add_columns(
    connection: &Connection,
    wanted: &Connection,
    table: &str,
    problems: &mut Vec<String>,
) -> Result<(), rusqlite::Error> {
    let found = columns(connection, table)?;
    let declared = columns(wanted, table)?;
    for name in found.keys().filter(|name| !declared.contains_key(*name)) {
        problems.push(format!("{table}.{name} is not a column this build knows"));
    }
    for (name, column) in &declared {
        match found.get(name) {
            Some(existing) if existing == column => {}
            Some(_) => problems.push(format!("{table}.{name} has a different type")),
            None if column.primary_key != 0 || (column.not_null && column.default.is_none()) => {
                problems.push(format!(
                    "{table}.{name} is missing and cannot be added to an existing table"
                ));
            }
            None => {
                let mut definition = format!("\"{name}\" {}", column.kind);
                if column.not_null {
                    definition.push_str(" NOT NULL");
                }
                if let Some(default) = &column.default {
                    definition.push_str(" DEFAULT ");
                    definition.push_str(default);
                }
                connection
                    .execute_batch(&format!("ALTER TABLE \"{table}\" ADD COLUMN {definition}"))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
