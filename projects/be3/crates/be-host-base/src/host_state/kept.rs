//! Where the host's own state is kept: `host.sqlite3`, which only a `Keeper` reads and writes.
//! In a native host the `HostStateStore` holds its keeper; on the web a worker of the host's own
//! does, and the page's store sends it each `Write` (projects/be3/decisions/the_web_page_never_waits.md). The
//! accounts are kept apart, by the block stack (`accounts.rs`).

use std::{collections::BTreeMap, path::Path};

use rusqlite::{Connection, params};
use uuid::Uuid;

use super::{HostStateError, store::Held};

const SCHEMA: &str = "
    CREATE TABLE host_settings (
        key   TEXT PRIMARY KEY,
        value BLOB NOT NULL
    );
    CREATE TABLE kept (
        name    TEXT PRIMARY KEY,
        content BLOB NOT NULL
    );
";

/// What the host keeps on the device for the root, as the root handed it over (`be3:root`): how
/// the displays (`configure-displays`) and the input devices (`configure-input`) are set up, and
/// what is the root's own (`keep`); and the background its window last had, which it opens with
/// before the root's first frame.
#[derive(Clone, Copy, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Kept {
    Background,
    Displays,
    Input,
    Root,
}

impl Kept {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Displays => "displays",
            Self::Input => "input",
            Self::Root => "root",
        }
    }
}

/// A change to the host's state, made to the store's copy at once and kept by its `Keeper`.
#[derive(Clone, Debug, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Write {
    SetSetting { key: String, value: Vec<u8> },
    Keep { kept: Kept, content: Vec<u8> },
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
            kept: self.kept()?,
        })
    }

    fn kept(&self) -> Result<BTreeMap<String, Vec<u8>>, HostStateError> {
        let mut rows = self.connection.prepare("SELECT name, content FROM kept")?;
        let kept = rows
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(kept)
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
            Write::Keep { kept, content } => {
                self.connection.execute(
                    "INSERT INTO kept (name, content) VALUES (?1, ?2)
                     ON CONFLICT(name) DO UPDATE SET content = excluded.content",
                    params![kept.name(), content],
                )?;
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
