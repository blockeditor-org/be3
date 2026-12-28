use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use be_block_store::StoreError;
use be_lib_sqlite_schema::{Database, SchemaError};
use rusqlite::{Connection, OptionalExtension as _, params};

use super::{Row, Scope, Table};

pub(super) const DATABASE: Database = Database {
    schema: SCHEMA,
    steps: &[],
};

const SCHEMA: &str = "
    CREATE TABLE refs (
        server       TEXT NOT NULL,
        account      BLOB NOT NULL,
        organization BLOB NOT NULL,
        kind         INTEGER NOT NULL,
        key          BLOB NOT NULL,
        value        BLOB NOT NULL,
        PRIMARY KEY (server, account, organization, kind, key)
    ) WITHOUT ROWID;
";

/// Rows of tables that may wait (`Table::waits`) are held here until the next commit: a write of
/// any other takes them along, and `write_waiting` is asked a while after the first
/// (projects/be3/decisions/edits_reach_the_disk_in_groups.md). So the database always holds the rows
/// as they all stood at some moment. A commit that fails leaves them waiting for the next.
pub(crate) struct SqliteRefs {
    held: Mutex<Held>,
    /// Told as a row begins to wait (`until_any_waits`).
    wait: tokio::sync::Notify,
    /// The bytes of every key and value written, deletions' keys included (`RefsDb::written`).
    written: AtomicU64,
    /// The tables whose rows a write fails on, for tests of a refs write that fails
    /// (`RefsDb::refuse`).
    #[cfg(test)]
    refused: Mutex<std::collections::HashSet<Table>>,
}

struct Held {
    connection: Connection,
    waiting: BTreeMap<Scope, Waiting>,
}

/// One scope's rows as they are to be, none for one that is gone.
type Waiting = BTreeMap<(Table, Vec<u8>), Option<Vec<u8>>>;

impl SqliteRefs {
    pub(crate) fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::with_connection(be_lib_sqlite_schema::open(path).map_err(failed)?)
    }

    pub(crate) fn in_memory() -> Result<Self, StoreError> {
        Self::with_connection(Connection::open_in_memory().map_err(failed)?)
    }

    fn with_connection(connection: Connection) -> Result<Self, StoreError> {
        be_lib_sqlite_schema::use_wal(&connection).map_err(failed)?;
        connection
            .pragma_update(None, "synchronous", "NORMAL")
            .map_err(failed)?;
        DATABASE.prepare(&connection).map_err(|error| match error {
            SchemaError::Newer(_) => StoreError::Newer,
            SchemaError::Mismatch(_) => {
                tracing::error!("the refs do not open: {error}");
                StoreError::Corrupt
            }
            SchemaError::Database(error) => failed(error),
            SchemaError::Step { .. } => StoreError::Io(std::io::Error::other(error)),
        })?;
        Ok(Self {
            held: Mutex::new(Held {
                connection,
                waiting: BTreeMap::new(),
            }),
            wait: tokio::sync::Notify::new(),
            written: AtomicU64::new(0),
            #[cfg(test)]
            refused: Mutex::default(),
        })
    }
}

impl SqliteRefs {
    pub(crate) fn load(&self, scope: &Scope) -> Result<Vec<Row>, StoreError> {
        let held = self.held.lock().unwrap();
        let mut statement = held
            .connection
            .prepare_cached(
                "SELECT kind, key, value FROM refs
                 WHERE server = ?1 AND account = ?2 AND organization = ?3 AND kind != ?4",
            )
            .map_err(failed)?;
        let rows = statement
            .query_map(
                params![
                    scope.server,
                    scope.account.as_bytes().as_slice(),
                    scope.organization.as_bytes().as_slice(),
                    // Read one at a time (`get`), never all held at once.
                    i64::from(Table::LocalThumbnailPicture.code()),
                ],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, Vec<u8>>(2)?,
                    ))
                },
            )
            .map_err(failed)?;
        let mut loaded = Waiting::new();
        for row in rows {
            let (kind, key, value) = row.map_err(failed)?;
            let table = u8::try_from(kind).ok().and_then(Table::from_code);
            let table = table.ok_or(StoreError::Newer)?;
            loaded.insert((table, key), Some(value));
        }
        for ((table, key), value) in held.waiting.get(scope).into_iter().flatten() {
            if *table != Table::LocalThumbnailPicture {
                loaded.insert((*table, key.clone()), value.clone());
            }
        }
        Ok(loaded
            .into_iter()
            .filter(|(_, value)| value.is_some())
            .map(|((table, key), value)| Row { table, key, value })
            .collect())
    }

    /// Deletes every row of `scope`.
    pub(crate) fn forget(&self, scope: &Scope) -> Result<(), StoreError> {
        let mut held = self.held.lock().unwrap();
        held.waiting.remove(scope);
        held.connection
            .execute(
                "DELETE FROM refs WHERE server = ?1 AND account = ?2 AND organization = ?3",
                params![
                    scope.server,
                    scope.account.as_bytes().as_slice(),
                    scope.organization.as_bytes().as_slice(),
                ],
            )
            .map_err(failed)?;
        Ok(())
    }

    /// The value of `scope`'s row of `table` keyed `key`, if it has one.
    pub(crate) fn get(
        &self,
        scope: &Scope,
        table: Table,
        key: &[u8],
    ) -> Result<Option<Vec<u8>>, StoreError> {
        use rusqlite::OptionalExtension;
        let held = self.held.lock().unwrap();
        let waiting = held.waiting.get(scope);
        if let Some(value) = waiting.and_then(|rows| rows.get(&(table, key.to_vec()))) {
            return Ok(value.clone());
        }
        let mut statement = held
            .connection
            .prepare_cached(
                "SELECT value FROM refs
                 WHERE server = ?1 AND account = ?2 AND organization = ?3 AND kind = ?4
                 AND key = ?5",
            )
            .map_err(failed)?;
        statement
            .query_row(
                params![
                    scope.server,
                    scope.account.as_bytes().as_slice(),
                    scope.organization.as_bytes().as_slice(),
                    i64::from(table.code()),
                    key,
                ],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(failed)
    }

    /// Leaves `rows` waiting if all of them may; else writes them at once, with every row that
    /// waits. Failing, it leaves none of them to be written later.
    pub(crate) fn write(&self, scope: &Scope, rows: Vec<Row>) -> Result<(), StoreError> {
        let mut held = self.held.lock().unwrap();
        if !rows.iter().all(|row| row.table.waits()) {
            return self.commit(&mut held, (scope, &rows));
        }
        if rows.is_empty() {
            return Ok(());
        }
        let waiting = held.waiting.entry(scope.clone()).or_default();
        waiting.extend(
            rows.into_iter()
                .map(|row| ((row.table, row.key), row.value)),
        );
        self.wait.notify_one();
        Ok(())
    }

    /// Writes the rows that wait.
    pub(crate) fn write_waiting(&self) -> Result<(), StoreError> {
        let mut held = self.held.lock().unwrap();
        match held.waiting.is_empty() {
            true => Ok(()),
            false => self.commit(&mut held, (&super::RefsDb::DEVICE, &[])),
        }
    }

    /// Whether any row waits.
    pub(crate) fn any_waits(&self) -> bool {
        !self.held.lock().unwrap().waiting.is_empty()
    }

    /// Returns once any row waits.
    pub(crate) async fn until_any_waits(&self) {
        while !self.any_waits() {
            self.wait.notified().await;
        }
    }

    /// Whether a row of `scope` waits in one of `tables` whose key begins with `prefix`.
    pub(crate) fn waits(&self, scope: &Scope, tables: &[Table], prefix: &[u8]) -> bool {
        let held = self.held.lock().unwrap();
        let Some(waiting) = held.waiting.get(scope) else {
            return false;
        };
        tables.iter().any(|table| {
            let mut from = waiting.range((*table, prefix.to_vec())..);
            from.next()
                .is_some_and(|((of, key), _)| of == table && key.starts_with(prefix))
        })
    }

    /// Writes every row that waits, and `now` in the scope it is of, in one transaction.
    fn commit(&self, held: &mut Held, now: (&Scope, &[Row])) -> Result<(), StoreError> {
        let Held {
            connection,
            waiting,
        } = held;
        let waited = waiting.iter().flat_map(|(scope, rows)| {
            rows.iter()
                .map(move |((table, key), value)| (scope, *table, key, value))
        });
        let (scope, now) = now;
        let now = now
            .iter()
            .map(|row| (scope, row.table, &row.key, &row.value));
        let rows = waited.chain(now);
        #[cfg(test)]
        {
            let refused = self.refused.lock().unwrap();
            if rows.clone().any(|(_, table, ..)| refused.contains(&table)) {
                return Err(StoreError::Io(std::io::Error::other(
                    "a test refuses this table's rows",
                )));
            }
        }
        let transaction = be_lib_sqlite_schema::write_transaction(connection).map_err(failed)?;
        let mut bytes = 0;
        {
            let mut upsert = transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO refs (server, account, organization, kind, key, value)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .map_err(failed)?;
            let mut delete = transaction
                .prepare_cached(
                    "DELETE FROM refs
                     WHERE server = ?1 AND account = ?2 AND organization = ?3 AND kind = ?4
                       AND key = ?5",
                )
                .map_err(failed)?;
            for (scope, table, key, value) in rows {
                bytes += key.len() + value.as_ref().map_or(0, Vec::len);
                let account = scope.account.as_bytes().as_slice();
                let organization = scope.organization.as_bytes().as_slice();
                let kind = i64::from(table.code());
                match value {
                    Some(value) => upsert
                        .execute(params![
                            scope.server,
                            account,
                            organization,
                            kind,
                            key,
                            value
                        ])
                        .map_err(failed)?,
                    None => delete
                        .execute(params![scope.server, account, organization, kind, key])
                        .map_err(failed)?,
                };
            }
        }
        transaction.commit().map_err(failed)?;
        self.written.fetch_add(bytes as u64, Ordering::Relaxed);
        waiting.clear();
        Ok(())
    }
}

impl SqliteRefs {
    /// Writes `row`, of a table that may not wait, unless one with its key is there, and answers
    /// the value of the one there. Nothing else writes the database meanwhile: one process has it
    /// open, once.
    pub(crate) fn insert_new(
        &self,
        scope: &Scope,
        row: &Row,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        let mut held = self.held.lock().unwrap();
        let there = held
            .connection
            .prepare_cached(
                "SELECT value FROM refs
                 WHERE server = ?1 AND account = ?2 AND organization = ?3 AND kind = ?4
                   AND key = ?5",
            )
            .map_err(failed)?
            .query_row(
                params![
                    scope.server,
                    scope.account.as_bytes().as_slice(),
                    scope.organization.as_bytes().as_slice(),
                    i64::from(row.table.code()),
                    row.key
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        if there.is_none() {
            self.commit(&mut held, (scope, std::slice::from_ref(row)))?;
        }
        Ok(there)
    }

    #[cfg(test)]
    pub(crate) fn written(&self) -> u64 {
        self.written.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn refuse(&self, table: Table, refused: bool) {
        let mut tables = self.refused.lock().unwrap();
        match refused {
            true => tables.insert(table),
            false => tables.remove(&table),
        };
    }
}

/// `error` as the store's: a file that is no whole database reads no better another time.
fn failed(error: rusqlite::Error) -> StoreError {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match error.sqlite_error_code() {
        Some(DatabaseCorrupt | NotADatabase) => StoreError::Corrupt,
        _ => StoreError::Io(std::io::Error::other(error)),
    }
}
