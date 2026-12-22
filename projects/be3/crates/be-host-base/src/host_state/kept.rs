//! Where the host's own state is kept: `host.sqlite3`, which only a `Keeper` reads and writes.
//! In a native host the `HostStateStore` holds its keeper; on the web a worker of the host's own
//! does, and the page's store sends it each `Write` (projects/be3/decisions/the_web_page_never_waits.md). The
//! accounts are kept apart, by the block stack (`accounts.rs`).

use std::{collections::BTreeMap, path::Path};

use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use super::{HostStateError, store::Held};

const SCHEMA: &str = "
    CREATE TABLE host_settings (
        key   TEXT PRIMARY KEY,
        value BLOB NOT NULL
    );
    CREATE TABLE input_settings (
        id      INTEGER PRIMARY KEY CHECK (id = 0),
        content BLOB NOT NULL
    );
    CREATE TABLE display_settings (
        id      INTEGER PRIMARY KEY CHECK (id = 0),
        content BLOB NOT NULL
    );
    CREATE TABLE remapper (
        id      INTEGER PRIMARY KEY CHECK (id = 0),
        content BLOB NOT NULL
    );
";

/// A change to the host's state, made to the store's copy at once and kept by its `Keeper`.
#[derive(Clone, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Write {
    SetSetting { key: String, value: Vec<u8> },
    SetInputSettings(Vec<u8>),
    SetDisplaySettings(Vec<u8>),
    SetRemapper(Option<Vec<u8>>),
}

impl Write {
    /// What the change keeps, in words for the person, for a change that could not be kept.
    pub fn what(&self) -> String {
        "a setting".to_owned()
    }
}

enum Opened {
    Incompatible(String),
    Failed(HostStateError),
}

impl Opened {
    fn into_error(self) -> HostStateError {
        match self {
            Self::Incompatible(problems) => HostStateError::from(problems),
            Self::Failed(error) => error,
        }
    }
}

impl From<rusqlite::Error> for Opened {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<be_lib_sqlite_schema::SchemaError> for Opened {
    fn from(error: be_lib_sqlite_schema::SchemaError) -> Self {
        match error {
            be_lib_sqlite_schema::SchemaError::Mismatch(problems) => {
                Self::Incompatible(problems.join("; "))
            }
            be_lib_sqlite_schema::SchemaError::Database(error) => error.into(),
        }
    }
}

fn with_schema(connection: Connection, schema: &str) -> Result<Connection, Opened> {
    connection.pragma_update(None, "foreign_keys", true)?;
    be_lib_sqlite_schema::ensure(&connection, schema)?;
    Ok(connection)
}

/// Opens the database at `path` with `schema`; one an incompatible build made is deleted and
/// made afresh, which the person is told of as `cleared`.
pub fn open_or_clear(
    path: &Path,
    schema: &str,
    cleared: &str,
) -> Result<Connection, HostStateError> {
    match with_schema(be_lib_sqlite_schema::open(path)?, schema) {
        Err(Opened::Incompatible(problems)) => {
            for stale in [
                path.to_owned(),
                path.with_extension("sqlite3-wal"),
                path.with_extension("sqlite3-shm"),
            ] {
                match std::fs::remove_file(&stale) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(HostStateError::from(error.to_string()));
                    }
                    _ => {}
                }
            }
            crate::notices::report(format!("{cleared}: {problems}"));
            with_schema(be_lib_sqlite_schema::open(path)?, schema).map_err(Opened::into_error)
        }
        opened => opened.map_err(Opened::into_error),
    }
}

/// The settings `table` holds, by key, each value as `be_wasm_schema` encodes it.
pub fn settings(
    connection: &Connection,
    table: &str,
) -> Result<BTreeMap<String, Vec<u8>>, HostStateError> {
    let mut statement = connection.prepare(&format!("SELECT key, value FROM {table}"))?;
    let settings = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(settings)
}

/// Reads and writes `host.sqlite3`.
pub struct Keeper {
    connection: Connection,
}

impl Keeper {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let connection = open_or_clear(
            path.as_ref(),
            SCHEMA,
            "This device's settings came from an incompatible build of be-host, so they were cleared",
        )?;
        Ok(Self { connection })
    }

    pub(super) fn in_memory() -> Self {
        let connection = Connection::open_in_memory().expect("in-memory sqlite always opens");
        Self {
            connection: with_schema(connection, SCHEMA)
                .ok()
                .expect("in-memory sqlite always initializes"),
        }
    }

    /// Everything the store holds a copy of (`HostStateStore`).
    pub fn read(&self) -> Result<Held, HostStateError> {
        Ok(Held {
            settings: settings(&self.connection, "host_settings")?,
            input_settings: self.content("input_settings")?,
            display_settings: self.content("display_settings")?,
            remapper: self.content("remapper")?,
        })
    }

    fn content(&self, table: &str) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self
            .connection
            .query_row(&format!("SELECT content FROM {table}"), [], |row| {
                row.get(0)
            })
            .optional()?)
    }

    fn set_content(&self, table: &str, content: &[u8]) -> Result<(), HostStateError> {
        self.connection.execute(
            &format!(
                "INSERT INTO {table} (id, content) VALUES (0, ?1)
                 ON CONFLICT(id) DO UPDATE SET content = excluded.content"
            ),
            params![content],
        )?;
        Ok(())
    }

    pub fn keep(&self, write: &Write) -> Result<(), HostStateError> {
        match write {
            Write::SetSetting { key, value } => {
                self.connection.execute(
                    "INSERT INTO host_settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, value],
                )?;
            }
            Write::SetInputSettings(content) => self.set_content("input_settings", content)?,
            Write::SetDisplaySettings(content) => self.set_content("display_settings", content)?,
            Write::SetRemapper(Some(content)) => self.set_content("remapper", content)?,
            Write::SetRemapper(None) => {
                self.connection.execute("DELETE FROM remapper", [])?;
            }
        }
        Ok(())
    }
}

pub fn parse_uuid(value: String) -> Result<Uuid, rusqlite::Error> {
    Uuid::parse_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            value.len(),
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
