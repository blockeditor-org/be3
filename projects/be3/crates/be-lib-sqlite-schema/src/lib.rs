use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use rusqlite::Connection;

/// Why a database does not open. It is as it was before, whichever it is.
#[derive(Debug)]
pub enum SchemaError {
    Database(rusqlite::Error),
    /// The step of this number did not do its work (`Database::steps`).
    Step {
        number: usize,
        why: StepError,
    },
    /// It is not as this build declares it, and no step makes it so.
    Mismatch(Vec<String>),
    /// A newer build made it, which an update of the app reads: nothing may be written to it, and
    /// it is no damage to offer the person to delete.
    Newer(Vec<String>),
}

impl fmt::Display for SchemaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "{error}"),
            Self::Step { number, why } => write!(
                formatter,
                "step {number} of bringing the database up to date failed: {why}"
            ),
            Self::Mismatch(problems) => write!(
                formatter,
                "the database is not as this build declares it: {}. A change that nothing adds in \
                 place needs a step (projects/be3/guides/frozen_formats.md, \"A step for a table\")",
                problems.join("; ")
            ),
            Self::Newer(problems) => write!(
                formatter,
                "a newer version made the database: {}",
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

/// A database as this build keeps it.
pub struct Database {
    /// The tables and indexes, as `CREATE` statements.
    pub schema: &'static str,
    /// What brings one an earlier build made to `schema` where nothing can be added in place
    /// (`Database::prepare`), oldest first. A step's number is its place here, from one, and is
    /// kept in the database, so one that was on main is never changed, moved or removed.
    pub steps: &'static [Step],
}

pub struct Step {
    /// The schema of the build just before it. A database is brought to it first, as one that
    /// lacks what was added in place since the step before may be of any build in between.
    pub before: &'static str,
    pub run: Run,
}

pub enum Run {
    Sql(&'static str),
    /// Reads what is there with types of its own, never this build's, which change after it. It
    /// neither begins nor ends a transaction, and foreign keys are not enforced while it runs.
    Rust(fn(&Connection) -> Result<(), StepError>),
}

pub type StepError = Box<dyn Error + Send + Sync>;

impl Step {
    fn run(&self, connection: &Connection) -> Result<(), StepError> {
        match self.run {
            Run::Sql(sql) => Ok(connection.execute_batch(sql)?),
            Run::Rust(run) => run(connection),
        }
    }
}

/// Why step `number` failed: a file that is no sound database is no fault of the step.
fn step_failed(number: usize, why: StepError) -> SchemaError {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match why.downcast::<rusqlite::Error>() {
        Ok(error) => match error.sqlite_error_code() {
            Some(DatabaseCorrupt | NotADatabase) => SchemaError::Database(*error),
            _ => SchemaError::Step { number, why: error },
        },
        Err(why) => SchemaError::Step { number, why },
    }
}

impl Database {
    /// Brings the open database to `schema`: runs the steps it has not had, in order, each on the
    /// schema it starts from, then adds what may be added in place (`grow`), all in one
    /// transaction, so one cut short anywhere opens as before the next time. One with nothing in
    /// it is made whole, without the steps.
    pub fn prepare(&self, connection: &Connection) -> Result<(), SchemaError> {
        // Enforced, dropping a table for a step to make it anew would delete what points to it.
        // The switch does nothing within a transaction.
        let enforced: bool =
            connection.pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
        connection.pragma_update(None, "foreign_keys", false)?;
        let prepared = self.prepare_at_once(connection);
        connection.pragma_update(None, "foreign_keys", enforced)?;
        prepared
    }

    fn prepare_at_once(&self, connection: &Connection) -> Result<(), SchemaError> {
        // A write transaction, so two connections with a busy timeout opening one new database at
        // once take turns: deferred, both would read no tables and the second to write would fail.
        let transaction = write_transaction(connection)?;
        let kept: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let had = usize::try_from(kept).unwrap_or(usize::MAX);
        let Some(missing) = self.steps.get(had..) else {
            let known = self.steps.len();
            return Err(SchemaError::Newer(vec![format!(
                "it had {kept} steps, of which this build knows {known}"
            )]));
        };
        let mut last = None;
        if !missing.is_empty() && !objects(&transaction)?.is_empty() {
            for (number, step) in (had + 1..).zip(missing) {
                arrive(&transaction, step.before, last)?;
                step.run(&transaction)
                    .map_err(|why| step_failed(number, why))?;
                last = Some(number);
            }
            let dangling = dangling(&transaction)?;
            if !dangling.is_empty() {
                let why = format!("rows are left that name none: {}", dangling.join("; "));
                return Err(step_failed(self.steps.len(), why.into()));
            }
        }
        arrive(&transaction, self.schema, last)?;
        if !missing.is_empty() {
            let had = i64::try_from(self.steps.len()).expect("steps are counted by hand");
            transaction.pragma_update(None, "user_version", had)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Whether every database there is comes to `schema`: an empty one of the build before each
    /// step, and one of each build that `kept` tells of, has what a new one has and no more once
    /// it is prepared. Each crate with a database has a test of this.
    ///
    /// `kept` is the SQL that made a database: the first of it as the format was frozen, and each
    /// after what a change since did to one. None is ever edited. It is empty for a database that is
    /// not frozen.
    pub fn check(&self, kept: &[&str]) -> Result<(), SchemaError> {
        let new = Connection::open_in_memory()?;
        self.prepare(&new)?;
        self.prepare(&new)?;
        let wanted = objects(&new)?;
        let arrives = |older: &Connection| {
            self.prepare(older)?;
            let mut left = objects(older)?;
            left.retain(|name, _| !wanted.contains_key(name));
            match left.into_keys().next() {
                Some(name) => {
                    let why = format!("{name} is left, which the schema does not declare");
                    Err(step_failed(self.steps.len(), why.into()))
                }
                None => Ok(()),
            }
        };
        for (had, step) in self.steps.iter().enumerate() {
            let older = Connection::open_in_memory()?;
            older.execute_batch(step.before)?;
            older.pragma_update(None, "user_version", i64::try_from(had).unwrap_or(i64::MAX))?;
            arrives(&older)?;
        }
        let made = Connection::open_in_memory()?;
        for (at, change) in kept.iter().enumerate() {
            made.execute_batch(change)?;
            let older = Connection::open_in_memory()?;
            older.execute_batch(&kept[..=at].join("\n"))?;
            arrives(&older)?;
        }
        if !kept.is_empty() {
            let mut lacks = names(&new)?;
            let has = names(&made)?;
            lacks.retain(|name| !has.contains(name));
            if !lacks.is_empty() {
                let why = format!(
                    "the kept databases lack {}: add the SQL that adds it to one",
                    lacks.into_iter().collect::<Vec<_>>().join(", ")
                );
                return Err(SchemaError::Mismatch(vec![why]));
            }
        }
        Ok(())
    }
}

/// Brings the database to `declared` in place (`grow`). After the step `last`, one that does not
/// fit is the step's doing, and no damage to clear the database for.
fn arrive(connection: &Connection, declared: &str, last: Option<usize>) -> Result<(), SchemaError> {
    grow(connection, declared).map_err(|error| match (error, last) {
        (SchemaError::Newer(problems) | SchemaError::Mismatch(problems), Some(number)) => {
            step_failed(number, problems.join("; ").into())
        }
        (error, _) => error,
    })
}

/// The tables with rows whose foreign keys name no row.
fn dangling(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection
        .prepare("SELECT DISTINCT \"table\" || ' to ' || parent FROM pragma_foreign_key_check")?;
    statement.query_map([], |row| row.get(0))?.collect()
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

impl Object {
    /// Whether it is declared as `other` is, but for spaces and comments.
    fn says(&self, other: &Self) -> bool {
        tokens(&self.sql) == tokens(&other.sql)
    }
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

/// Adds a missing table, index, or a missing column that has a default, within the caller's
/// transaction, and refuses anything else (a column retyped, a constraint changed, a unique index
/// on a table that is there). Keep `CHECK`
/// off values that may grow (roles, access levels): SQLite rebuilds a table to change one. A table
/// or column this build does not know is a newer build's, added in place without a step.
fn grow(connection: &Connection, declared: &str) -> Result<(), SchemaError> {
    let wanted = Connection::open_in_memory()?;
    wanted.execute_batch(declared)?;
    let existing = objects(connection)?;
    let mut problems = Vec::new();
    let wanted_objects = objects(&wanted)?;
    let mut unknown: Vec<String> = existing
        .iter()
        .filter(|(name, object)| object.kind == "table" && !wanted_objects.contains_key(*name))
        .map(|(name, _)| format!("{name} is not a table this build knows"))
        .collect();
    // An index is made once its table is.
    let (tables, indexes): (Vec<_>, Vec<_>) = wanted_objects
        .into_iter()
        .partition(|(_, object)| object.kind == "table");
    for (name, object) in tables.into_iter().chain(indexes) {
        let found = existing.get(&name);
        // The rows there may have two of what it wants one of, which no check on an empty database
        // tells.
        if unique_index(&object)
            && existing.contains_key(&object.table)
            && found.is_none_or(|found| !found.says(&object))
        {
            problems.push(format!(
                "{name} is a unique index the table was made without"
            ));
            continue;
        }
        let Some(found) = found else {
            connection.execute_batch(&object.sql)?;
            continue;
        };
        if found.kind != object.kind || found.table != object.table {
            problems.push(format!("{name} is a {} on {}", found.kind, found.table));
        } else if object.kind == "index" && !found.says(&object) {
            connection.execute_batch(&format!("DROP INDEX \"{name}\"; {}", object.sql))?;
        } else if object.kind == "table" {
            add_columns(connection, &wanted, &name, &mut problems, &mut unknown)?;
            // A column added has none of the constraints it is declared with.
            if constraints(connection, &name)? != constraints(&wanted, &name)? {
                problems.push(format!("{name} has other constraints"));
            }
        }
    }
    if !unknown.is_empty() {
        return Err(SchemaError::Newer(unknown));
    }
    if !problems.is_empty() {
        return Err(SchemaError::Mismatch(problems));
    }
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

fn unique_index(object: &Object) -> bool {
    object.kind == "index" && tokens(&object.sql)[1].eq_ignore_ascii_case("UNIQUE")
}

/// The tables, indexes and columns, a column as `table.column`.
fn names(connection: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for (name, object) in objects(connection)? {
        if object.kind == "table" {
            let columns = columns(connection, &name)?;
            names.extend(columns.into_keys().map(|column| format!("{name}.{column}")));
        }
        names.insert(name);
    }
    Ok(names)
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

/// What the table's foreign keys, `UNIQUE`s, `CHECK`s and `written` say, in no order.
fn constraints(connection: &Connection, table: &str) -> rusqlite::Result<BTreeSet<String>> {
    let mut statement = connection.prepare(
        "SELECT 'references ' || \"table\" || group_concat(
                    ' ' || \"from\" || ' ' || coalesce(\"to\", ''), ',' ORDER BY seq
                ) || ' ' || on_update || ' ' || on_delete
             FROM pragma_foreign_key_list(?1) GROUP BY id
         UNION ALL
         SELECT 'unique ' || (
                    SELECT group_concat(name, ',' ORDER BY seqno) FROM pragma_index_info(list.name)
                )
             FROM pragma_index_list(?1) AS list WHERE origin = 'u'",
    )?;
    let mut all: BTreeSet<String> = statement
        .query_map([table], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let sql: String = connection.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |row| row.get(0),
    )?;
    all.extend(checks(&sql));
    all.extend(written(&sql));
    Ok(all)
}

/// What else only the words of a `CREATE TABLE` tell: how a column compares (`COLLATE`),
/// `AUTOINCREMENT`, and what comes after the columns (`STRICT`, `WITHOUT ROWID`).
fn written(sql: &str) -> Vec<String> {
    let plain = |token: &str| token.trim_matches('"').to_lowercase();
    let tokens = tokens(sql);
    let mut all = Vec::new();
    let mut depth = 0_usize;
    let mut column = "";
    for (at, token) in tokens.iter().enumerate() {
        let next = tokens.get(at + 1).copied().unwrap_or_default();
        match *token {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            _ if token.eq_ignore_ascii_case("COLLATE") => {
                all.push(format!("{} collate {}", plain(column), plain(next)));
            }
            _ if token.eq_ignore_ascii_case("AUTOINCREMENT") => all.push("autoincrement".into()),
            _ => {}
        }
        match *token {
            "(" | "," if depth == 1 => column = next,
            ")" if depth == 0 => {
                all.extend(
                    tokens[at + 1..]
                        .split(|token| *token == ",")
                        .map(|said| plain(&said.join(" "))),
                );
                break;
            }
            _ => {}
        }
    }
    all.retain(|said| !said.is_empty());
    all
}

/// The `CHECK`s of a `CREATE TABLE`, which SQLite tells only as it was written: but for spaces, the
/// case of words, and the quotes it puts round a name as a step renames it.
fn checks(sql: &str) -> Vec<String> {
    let tokens = tokens(sql);
    let mut checks = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        at += 1;
        if !tokens[at - 1].eq_ignore_ascii_case("CHECK") {
            continue;
        }
        let start = at;
        let mut depth = 0_usize;
        while let Some(token) = tokens.get(at) {
            at += 1;
            match *token {
                "(" => depth += 1,
                ")" => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        let said = tokens[start..at]
            .iter()
            .map(|token| match token.as_bytes() {
                [b'\'', ..] => (*token).to_owned(),
                _ => token.trim_matches('"').to_lowercase(),
            });
        checks.push(format!("check {}", said.collect::<Vec<_>>().join(" ")));
    }
    checks
}

/// The words, quoted names, strings and signs of `sql`, without its spaces and comments.
fn tokens(sql: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut rest = sql.trim_start();
    while let Some(first) = rest.chars().next() {
        let within = |end: &str, from: usize| {
            (rest[from..].find(end)).map_or(rest.len(), |at| from + at + end.len())
        };
        let word = |letter: char| letter.is_alphanumeric() || letter == '_';
        let (end, said) = match first {
            '-' if rest.starts_with("--") => (within("\n", 2), false),
            '/' if rest.starts_with("/*") => (within("*/", 2), false),
            // A quote doubled within makes two tokens, always the same two.
            '\'' => (within("'", 1), true),
            '"' => (within("\"", 1), true),
            '`' => (within("`", 1), true),
            '[' => (within("]", 1), true),
            _ if word(first) => (
                rest.find(|letter| !word(letter)).unwrap_or(rest.len()),
                true,
            ),
            _ => (first.len_utf8(), true),
        };
        if said {
            tokens.push(&rest[..end]);
        }
        rest = rest[end..].trim_start();
    }
    tokens
}

fn add_columns(
    connection: &Connection,
    wanted: &Connection,
    table: &str,
    problems: &mut Vec<String>,
    unknown: &mut Vec<String>,
) -> Result<(), rusqlite::Error> {
    let found = columns(connection, table)?;
    let declared = columns(wanted, table)?;
    for name in found.keys().filter(|name| !declared.contains_key(*name)) {
        unknown.push(format!("{table}.{name} is not a column this build knows"));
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
