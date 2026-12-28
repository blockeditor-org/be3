//! Where the host's own state is kept: `host.sqlite3`, which only a `Keeper` reads and writes.
//! In a native host the `HostStateStore` holds its keeper; on the web a worker of the host's own
//! does, and the page's store sends it each `Write` (projects/be3/decisions/the_web_page_never_waits.md). The
//! accounts are kept apart, by the block stack (`accounts.rs`).

use std::{collections::BTreeMap, path::Path};

use be_lib_sqlite_schema::{Database, SchemaError};
use rusqlite::{Connection, params};

use super::{HostStateError, store::Held};

pub(super) const DATABASE: Database = Database {
    schema: SCHEMA,
    steps: &[],
};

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

fn prepared(connection: Connection, database: &Database) -> Result<Connection, SchemaError> {
    connection.pragma_update(None, "foreign_keys", true)?;
    database.prepare(&connection)?;
    Ok(connection)
}

/// Opens the `database` at `path`.
pub fn open(path: &Path, database: &Database) -> Result<Connection, HostStateError> {
    Ok(prepared(be_lib_sqlite_schema::open(path)?, database)?)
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

const CLEARED: &str =
    "This device's settings came from an incompatible build of be-host, so they were cleared";
const NEWER: &str = "This device's settings were made by a newer version of the app, please \
    update. Until then they are left as they are, and what you change of them is not kept.";
const NOT_BROUGHT_ALONG: &str = "This device's settings could not be brought up to date. They are \
    left as they are, and what you change of them now is not kept";

/// Reads and writes `host.sqlite3`.
pub struct Keeper {
    connection: Connection,
}

impl Keeper {
    /// Opens what is kept at `path`. The person can do without it, so one of an incompatible build
    /// is cleared. One of a newer build, or one a step fails on, is left as it is, and nothing is
    /// kept as long as this runs. Each says so in a notice.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let path = path.as_ref();
        let connection = match prepared(be_lib_sqlite_schema::open(path)?, &DATABASE) {
            Err(error @ (SchemaError::Newer(_) | SchemaError::Step { .. })) => {
                let said = match error {
                    SchemaError::Newer(_) => NEWER,
                    _ => NOT_BROUGHT_ALONG,
                };
                crate::notices::report_with(said.to_owned(), error.to_string());
                return Ok(Self::in_memory());
            }
            Err(SchemaError::Mismatch(problems)) => {
                be_lib_sqlite_schema::delete(path)
                    .map_err(|error| HostStateError::from(error.to_string()))?;
                crate::notices::report(format!("{CLEARED}: {}", problems.join("; ")));
                open(path, &DATABASE)?
            }
            opened => opened?,
        };
        Ok(Self { connection })
    }

    pub(super) fn in_memory() -> Self {
        let connection = Connection::open_in_memory().expect("in-memory sqlite always opens");
        Self {
            connection: prepared(connection, &DATABASE)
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
