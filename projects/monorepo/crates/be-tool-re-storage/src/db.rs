//! The index on disk: SQLite beside the blobs, written by one thread in batches. A crash loses at most the batch not
//! yet written; the store's startup puts back what the files on disk say (`Store::open`).

use std::{
    collections::HashMap,
    path::Path,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

use rusqlite::{Connection, params};

use crate::{
    index::{Slot, Time},
    key::Key,
};

/// How long a change waits before it is written with the others that came meanwhile.
const BATCH: Duration = Duration::from_secs(1);

pub enum Op {
    Blob(Key, Time),
    /// Marks a blob used: the last of these for a blob in a batch is the one written.
    Touch(Key, Time),
    Forget(Key),
    Result {
        action: Key,
        slot: Slot,
        created: Time,
        outputs: Vec<Key>,
    },
    ForgetResult(Key),
    /// Marks a result given to a client: the last of these for a result in a batch is the one written.
    Served(Key, Time),
    /// Answers once everything sent before it is written.
    Flush(mpsc::SyncSender<()>),
}

pub struct Loaded {
    pub blobs: Vec<(Key, Time)>,
    /// Each result's action, slot, when it was stored, when a client was last given it, and its outputs.
    pub results: Vec<(Key, Slot, Time, Time, Vec<Key>)>,
}

#[derive(Clone)]
pub struct Db {
    sender: Sender<Op>,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<(Db, Loaded)> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(30))?;
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS blobs (
                 hash BLOB NOT NULL, size INTEGER NOT NULL, last_used INTEGER NOT NULL,
                 PRIMARY KEY (hash, size)) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS results (
                 hash BLOB NOT NULL, size INTEGER NOT NULL, slot BLOB NOT NULL, created INTEGER NOT NULL,
                 served INTEGER NOT NULL, outputs BLOB NOT NULL,
                 PRIMARY KEY (hash, size)) WITHOUT ROWID;",
        )?;
        let blobs = connection
            .prepare("SELECT hash, size, last_used FROM blobs")?
            .query_map([], |row| {
                Ok((key(row.get(0)?, row.get(1)?), row.get::<_, i64>(2)? as Time))
            })?
            .filter_map(|row| match row {
                Ok((Some(key), last_used)) => Some(Ok((key, last_used))),
                Ok((None, _)) => None,
                Err(error) => Some(Err(error)),
            })
            .collect::<rusqlite::Result<_>>()?;
        let results = connection
            .prepare(
                "SELECT hash, size, slot, created, served, outputs FROM results ORDER BY created",
            )?
            .query_map([], |row| {
                Ok((
                    key(row.get(0)?, row.get(1)?),
                    row.get::<_, Vec<u8>>(2)?,
                    row.get::<_, i64>(3)? as Time,
                    row.get::<_, i64>(4)? as Time,
                    unpack(&row.get::<_, Vec<u8>>(5)?),
                ))
            })?
            .filter_map(|row| match row {
                Ok((Some(action), slot, created, served, Some(outputs))) => {
                    let slot: Slot = slot.try_into().ok()?;
                    Some(Ok((action, slot, created, served, outputs)))
                }
                Ok(_) => None,
                Err(error) => Some(Err(error)),
            })
            .collect::<rusqlite::Result<_>>()?;
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("re-storage-db".to_owned())
            .spawn(move || write(connection, receiver))
            .expect("could not start the index's writer");
        Ok((Db { sender }, Loaded { blobs, results }))
    }

    pub fn send(&self, op: Op) {
        let _ = self.sender.send(op);
    }

    /// Waits until everything sent so far is written.
    pub fn flush(&self) {
        let (done, wait) = mpsc::sync_channel(1);
        self.send(Op::Flush(done));
        let _ = wait.recv();
    }
}

fn key(hash: Vec<u8>, size: i64) -> Option<Key> {
    Some(Key {
        hash: hash.try_into().ok()?,
        size: u64::try_from(size).ok()?,
    })
}

pub fn pack(keys: &[Key]) -> Vec<u8> {
    let mut packed = Vec::with_capacity(keys.len() * 40);
    for key in keys {
        packed.extend_from_slice(&key.hash);
        packed.extend_from_slice(&key.size.to_le_bytes());
    }
    packed
}

fn unpack(packed: &[u8]) -> Option<Vec<Key>> {
    if !packed.len().is_multiple_of(40) {
        return None;
    }
    Some(
        packed
            .as_chunks::<40>()
            .0
            .iter()
            .map(|chunk| Key {
                hash: chunk[..32].try_into().expect("40 bytes"),
                size: u64::from_le_bytes(chunk[32..].try_into().expect("40 bytes")),
            })
            .collect(),
    )
}

fn write(mut connection: Connection, receiver: Receiver<Op>) {
    loop {
        let Ok(first) = receiver.recv() else {
            return;
        };
        let mut batch = vec![first];
        let deadline = std::time::Instant::now() + BATCH;
        let mut closed = false;
        while !matches!(batch.last(), Some(Op::Flush(_))) {
            match receiver
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            {
                Ok(op) => batch.push(op),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if let Err(error) = commit(&mut connection, batch) {
            tracing::error!("could not write the index: {error}");
        }
        if closed {
            return;
        }
    }
}

fn commit(connection: &mut Connection, batch: Vec<Op>) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    let mut touched: HashMap<Key, Time> = HashMap::new();
    let mut served: HashMap<Key, Time> = HashMap::new();
    let mut flushed = Vec::new();
    {
        let mut put_blob = transaction.prepare_cached(
            "INSERT INTO blobs (hash, size, last_used) VALUES (?1, ?2, ?3)
             ON CONFLICT (hash, size) DO UPDATE SET last_used = max(last_used, excluded.last_used)",
        )?;
        let mut forget_blob =
            transaction.prepare_cached("DELETE FROM blobs WHERE hash = ?1 AND size = ?2")?;
        let mut put_result = transaction.prepare_cached(
            "INSERT OR REPLACE INTO results (hash, size, slot, created, served, outputs) VALUES (?1, ?2, ?3, ?4, ?4, ?5)",
        )?;
        let mut forget_result =
            transaction.prepare_cached("DELETE FROM results WHERE hash = ?1 AND size = ?2")?;
        for op in batch {
            match op {
                Op::Blob(key, last_used) => {
                    put_blob.execute(params![&key.hash[..], key.size as i64, last_used as i64])?;
                }
                Op::Touch(key, last_used) => {
                    let entry = touched.entry(key).or_insert(last_used);
                    *entry = (*entry).max(last_used);
                }
                Op::Forget(key) => {
                    touched.remove(&key);
                    forget_blob.execute(params![&key.hash[..], key.size as i64])?;
                }
                Op::Result {
                    action,
                    slot,
                    created,
                    outputs,
                } => {
                    put_result.execute(params![
                        &action.hash[..],
                        action.size as i64,
                        &slot[..],
                        created as i64,
                        pack(&outputs)
                    ])?;
                }
                Op::ForgetResult(action) => {
                    served.remove(&action);
                    forget_result.execute(params![&action.hash[..], action.size as i64])?;
                }
                Op::Served(action, at) => {
                    let entry = served.entry(action).or_insert(at);
                    *entry = (*entry).max(at);
                }
                Op::Flush(done) => flushed.push(done),
            }
        }
        let mut touch = transaction.prepare_cached(
            "UPDATE blobs SET last_used = max(last_used, ?3) WHERE hash = ?1 AND size = ?2",
        )?;
        for (key, last_used) in touched {
            touch.execute(params![&key.hash[..], key.size as i64, last_used as i64])?;
        }
        let mut serve = transaction.prepare_cached(
            "UPDATE results SET served = max(served, ?3) WHERE hash = ?1 AND size = ?2",
        )?;
        for (action, at) in served {
            serve.execute(params![&action.hash[..], action.size as i64, at as i64])?;
        }
    }
    transaction.commit()?;
    for done in flushed {
        let _ = done.send(());
    }
    Ok(())
}
