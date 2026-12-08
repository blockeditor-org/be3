//! Blobs and action results on disk, under the index's policy ([`crate::index`]).
//!
//! `DIR/cas/XX/HASH-SIZE` is each blob, `DIR/ac/XX/HASH-SIZE` each action's result (an ActionResult message), and
//! `DIR/index.sqlite` the index: when each blob was last used, and each result's slot, when it was stored and the
//! blobs it names. A blob is written to `DIR/tmp` and renamed into place once its digest is checked, so a file in
//! place is whole. At startup the files are what is held: the index's rows for missing files go, files it lacks are
//! added as last used when they were written, and a result goes unless its outputs are all held.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use prost::Message as _;
use sha2::{Digest as _, Sha256};
use tokio::{io::AsyncWriteExt, sync::Notify};
use tonic::Status;

use crate::{
    db::{Db, Op},
    index::{Index, Slot, TIERS, Time},
    key::Key,
    metrics::Metrics,
    proto::{re, relay},
    slot,
};

/// The largest stdout or stderr that comes with a result for a relay.
const PRINTED_BLOB: u64 = 64 << 10;

pub struct Config {
    pub dir: PathBuf,
    /// Eviction starts when the blobs fill more than this, and goes on until they fill 98% of it.
    pub max_bytes: u64,
    /// How many of a slot's newest results are its current versions.
    pub keep_versions: usize,
    /// Seconds a blob is kept after a client was told it is held, unless the disk holds nothing older: as long as
    /// buck2 goes on believing it (guides/build_server.md).
    pub window: u64,
}

/// Where the time comes from: the system's, or a test's.
pub trait Clock: Send + Sync {
    fn now(&self) -> Time;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Time {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    }
}

/// What the metrics show of the index.
pub struct State {
    pub bytes: [u64; 3],
    pub window_bytes: [u64; 3],
    pub oldest: [u64; 3],
    pub max_bytes: u64,
    pub blobs: u64,
    pub results: u64,
    pub slots: u64,
}

pub struct Store {
    config: Config,
    cas: PathBuf,
    ac: PathBuf,
    tmp: PathBuf,
    index: Mutex<Index>,
    db: Db,
    pub metrics: Metrics,
    clock: Box<dyn Clock>,
    next_temp: AtomicU64,
    /// Woken when a write takes the blobs past `max_bytes`.
    pub over: Notify,
}

impl Store {
    /// Opens the store in `config.dir`, making it if it is not there, and drops whatever is over its size.
    pub fn open(config: Config, clock: Box<dyn Clock>) -> io::Result<Store> {
        let cas = config.dir.join("cas");
        let ac = config.dir.join("ac");
        let tmp = config.dir.join("tmp");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp)?;
        for shard in 0..=255u8 {
            std::fs::create_dir_all(cas.join(format!("{shard:02x}")))?;
            std::fs::create_dir_all(ac.join(format!("{shard:02x}")))?;
        }
        let (db, loaded) = Db::open(&config.dir.join("index.sqlite")).map_err(io::Error::other)?;

        let files = scan(&cas)?;
        let mut index = Index::new(config.keep_versions);
        let mut known = HashSet::with_capacity(loaded.blobs.len());
        for (key, last_used) in loaded.blobs {
            if files.contains_key(&key) {
                index.insert(key, last_used);
                known.insert(key);
            } else {
                db.send(Op::Forget(key));
            }
        }
        for (key, written) in files {
            if !known.contains(&key) {
                index.insert(key, written);
                db.send(Op::Blob(key, written));
            }
        }
        let mut results: HashMap<Key, Time> = scan(&ac)?;
        for (action, slot, created, served, outputs) in loaded.results {
            if results.remove(&action).is_some()
                && index.put_result(action, slot, created, outputs).is_ok()
            {
                index.served(&action, served);
                continue;
            }
            let _ = std::fs::remove_file(path_in(&ac, &action));
            db.send(Op::ForgetResult(action));
        }
        // Results written after the index last was: they are dropped rather than read again.
        for action in results.keys() {
            let _ = std::fs::remove_file(path_in(&ac, action));
        }
        tracing::info!(
            "holding {} blobs, {} bytes, and {} action results",
            index.blob_count(),
            index.total_bytes(),
            index.result_count()
        );
        let store = Store {
            config,
            cas,
            ac,
            tmp,
            index: Mutex::new(index),
            db,
            metrics: Metrics::default(),
            clock,
            next_temp: AtomicU64::new(0),
            over: Notify::new(),
        };
        store.evict();
        Ok(store)
    }

    pub fn now(&self) -> Time {
        self.clock.now()
    }

    fn path(&self, key: &Key) -> PathBuf {
        path_in(&self.cas, key)
    }

    /// Waits until the index on disk has every change made so far.
    pub fn flush(&self) {
        self.db.flush();
    }

    /// Marks blobs used now, as a client was told they are held. Returns the ones that are not.
    pub fn use_blobs<'a>(&self, keys: impl IntoIterator<Item = &'a Key>) -> Vec<Key> {
        let now = self.now();
        let mut index = self.index.lock().expect("index");
        let mut missing = Vec::new();
        for key in keys {
            if key.is_empty_blob() {
                continue;
            }
            if index.touch(key, now) {
                self.db.send(Op::Touch(*key, now));
            } else {
                missing.push(*key);
            }
        }
        missing
    }

    /// FindMissingBlobs: the blobs not held. Those held are marked used, since the client now believes them held.
    pub fn find_missing(&self, keys: &[Key]) -> Vec<Key> {
        let missing = self.use_blobs(keys);
        Metrics::add(&self.metrics.found_missing, missing.len() as u64);
        Metrics::add(
            &self.metrics.found_present,
            (keys.len() - missing.len()) as u64,
        );
        missing
    }

    /// Whether a blob is held, without marking it used.
    pub fn has(&self, key: &Key) -> bool {
        key.is_empty_blob() || self.index.lock().expect("index").contains(key)
    }

    /// A blob's file, opened to read, or None if it is not held.
    pub async fn open_blob(&self, key: &Key) -> Option<tokio::fs::File> {
        if !self.use_blobs([key]).is_empty() {
            Metrics::add(&self.metrics.reads_missing, 1);
            return None;
        }
        match tokio::fs::File::open(self.path(key)).await {
            Ok(file) => {
                Metrics::add(&self.metrics.reads_found, 1);
                Some(file)
            }
            Err(error) => {
                self.lost(key, error);
                Metrics::add(&self.metrics.reads_missing, 1);
                None
            }
        }
    }

    /// A blob's bytes, or None if it is not held.
    pub async fn read(&self, key: &Key) -> Option<Vec<u8>> {
        if key.is_empty_blob() {
            return Some(Vec::new());
        }
        if !self.use_blobs([key]).is_empty() {
            Metrics::add(&self.metrics.reads_missing, 1);
            return None;
        }
        match tokio::fs::read(self.path(key)).await {
            Ok(data) if data.len() as u64 == key.size => {
                Metrics::add(&self.metrics.reads_found, 1);
                Metrics::add(&self.metrics.read_bytes, key.size);
                Some(data)
            }
            Ok(_) => {
                self.lost(key, io::Error::other("its file is the wrong size"));
                Metrics::add(&self.metrics.reads_missing, 1);
                None
            }
            Err(error) => {
                self.lost(key, error);
                Metrics::add(&self.metrics.reads_missing, 1);
                None
            }
        }
    }

    /// A message stored as a blob, or None if it is not held or does not decode.
    pub async fn read_message<M: prost::Message + Default>(&self, key: &Key) -> Option<M> {
        M::decode(self.read(key).await?.as_slice()).ok()
    }

    /// The index held a blob whose file is gone.
    fn lost(&self, key: &Key, error: io::Error) {
        tracing::warn!("{key:?} was held but could not be read: {error}");
        self.forget(key);
    }

    fn forget(&self, key: &Key) {
        let mut index = self.index.lock().expect("index");
        let results = index.remove(key);
        self.db.send(Op::Forget(*key));
        for action in results {
            let _ = std::fs::remove_file(path_in(&self.ac, &action));
            self.db.send(Op::ForgetResult(action));
        }
    }

    pub fn temp_path(&self) -> PathBuf {
        self.tmp
            .join(self.next_temp.fetch_add(1, Relaxed).to_string())
    }

    /// Stores a blob whose bytes are all here, checking that they are `key`'s.
    pub async fn write(&self, key: Key, data: &[u8]) -> Result<(), Status> {
        if Key::of(data) != key {
            return Err(Status::invalid_argument(format!(
                "the bytes sent for {key:?} are not its"
            )));
        }
        if key.is_empty_blob() || self.use_blobs([&key]).is_empty() {
            return Ok(());
        }
        let temp = self.temp_path();
        tokio::fs::write(&temp, data).await.map_err(internal)?;
        self.commit(&temp, key).await
    }

    /// Starts a blob that arrives in parts (ByteStream's Write).
    pub async fn upload(&self) -> Result<Upload, Status> {
        let path = self.temp_path();
        let file = tokio::fs::File::create(&path).await.map_err(internal)?;
        Ok(Upload {
            file,
            path,
            hasher: Sha256::new(),
            written: 0,
        })
    }

    /// Moves a checked file into place as `key`.
    async fn commit(&self, temp: &Path, key: Key) -> Result<(), Status> {
        tokio::fs::rename(temp, self.path(&key))
            .await
            .map_err(internal)?;
        let now = self.now();
        let over = {
            let mut index = self.index.lock().expect("index");
            if index.insert(key, now) {
                self.db.send(Op::Blob(key, now));
                Metrics::add(&self.metrics.written_blobs, 1);
                Metrics::add(&self.metrics.written_bytes, key.size);
            } else {
                self.db.send(Op::Touch(key, now));
            }
            index.total_bytes() > self.config.max_bytes
        };
        if over {
            self.over.notify_one();
        }
        Ok(())
    }

    /// The blobs a result names, outputs inside its output directories included.
    pub async fn outputs(&self, result: &re::ActionResult) -> Result<Vec<Key>, Status> {
        let mut keys = Vec::new();
        for file in &result.output_files {
            keys.push(Key::from_option(file.digest.as_ref())?);
        }
        for digest in [&result.stdout_digest, &result.stderr_digest]
            .into_iter()
            .flatten()
        {
            keys.push(Key::from_digest(digest)?);
        }
        for directory in &result.output_directories {
            let tree_key = Key::from_option(directory.tree_digest.as_ref())?;
            keys.push(tree_key);
            let tree: re::Tree = self.read_message(&tree_key).await.ok_or_else(|| {
                Status::failed_precondition(format!(
                    "the output directory's tree {tree_key:?} is not held"
                ))
            })?;
            for directory in tree.root.iter().chain(&tree.children) {
                for file in &directory.files {
                    keys.push(Key::from_option(file.digest.as_ref())?);
                }
            }
        }
        keys.retain(|key| !key.is_empty_blob());
        keys.sort();
        keys.dedup();
        Ok(keys)
    }

    /// The slot of an action's result, from its Command if the action and the Command are held.
    pub async fn slot_of(&self, action: &Key) -> Slot {
        let Some(action_message) = self.read_message::<re::Action>(action).await else {
            return slot::own_slot(action);
        };
        let command = match action_message.command_digest.as_ref().map(Key::from_digest) {
            Some(Ok(key)) => self.read_message::<re::Command>(&key).await,
            _ => None,
        };
        let Some(command) = command else {
            return slot::own_slot(action);
        };
        let mut files = Vec::new();
        if let Some(Ok(root)) = action_message
            .input_root_digest
            .as_ref()
            .map(Key::from_digest)
        {
            for path in slot::argument_files(&command) {
                if let Some(file) = self.file_in(root, &path).await {
                    files.push(file);
                }
            }
        }
        slot::slot(&command, &files)
    }

    /// The file at `path` in the tree under the directory `root`, if every part of it is held and it is no larger than
    /// an argument file would be.
    async fn file_in(&self, root: Key, path: &str) -> Option<Vec<u8>> {
        let parts: Vec<String> = path
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .map(str::to_owned)
            .collect();
        let (name, directories) = parts.split_last()?;
        let mut directory: re::Directory = self.read_message(&root).await?;
        for part in directories {
            let child = directory
                .directories
                .iter()
                .find(|child| child.name == *part)?;
            let key = Key::from_option(child.digest.as_ref()).ok()?;
            directory = self.read_message(&key).await?;
        }
        let file = directory.files.iter().find(|file| file.name == *name)?;
        let key = Key::from_option(file.digest.as_ref()).ok()?;
        if key.size > 1 << 20 {
            return None;
        }
        self.read(&key).await
    }

    /// Stores an action's result, which must name only blobs that are held.
    pub async fn put_result(&self, action: Key, result: &re::ActionResult) -> Result<(), Status> {
        let outputs = self.outputs(result).await?;
        let slot = self.slot_of(&action).await;
        let temp = self.temp_path();
        tokio::fs::write(&temp, result.encode_to_vec())
            .await
            .map_err(internal)?;
        let now = self.now();
        let mut index = self.index.lock().expect("index");
        if let Err(missing) = index.put_result(action, slot, now, outputs.clone()) {
            drop(index);
            let _ = std::fs::remove_file(&temp);
            return Err(Status::failed_precondition(format!(
                "the result names {} blobs that are not held, such as {:?}",
                missing.len(),
                missing[0]
            )));
        }
        // Renamed while the index is locked, so that an eviction dropping the result cannot run between.
        std::fs::rename(&temp, path_in(&self.ac, &action)).map_err(internal)?;
        for output in &outputs {
            index.touch(output, now);
            self.db.send(Op::Touch(*output, now));
        }
        self.db.send(Op::Result {
            action,
            slot,
            created: now,
            outputs,
        });
        Metrics::add(&self.metrics.results_stored, 1);
        Ok(())
    }

    /// An action's result, if it is held. Its outputs are marked used, since the client now believes them held.
    pub async fn get_result(&self, action: &Key) -> Option<re::ActionResult> {
        let found = self.serve_result(action, true).await;
        if found.is_some() {
            Metrics::add(&self.metrics.results_hit, 1);
        } else {
            Metrics::add(&self.metrics.results_missed, 1);
        }
        found
    }

    /// The result of `action` if every output it names is held, marking them used: the client now believes them held.
    /// `served` marks the result itself served, which a preload does not: what keeps a result preloaded is a build
    /// asking for it.
    async fn serve_result(&self, action: &Key, served: bool) -> Option<re::ActionResult> {
        let outputs = self
            .index
            .lock()
            .expect("index")
            .result(action)
            .map(|entry| entry.outputs.clone())?;
        if !self.use_blobs(&outputs).is_empty() {
            return None;
        }
        let data = tokio::fs::read(path_in(&self.ac, action)).await.ok()?;
        let result = re::ActionResult::decode(data.as_slice()).ok()?;
        if served {
            self.mark_served(action);
        }
        Some(result)
    }

    /// Notes that a client was given the result of `action` now, which keeps it preloaded for the window.
    fn mark_served(&self, action: &Key) {
        let now = self.now();
        self.index.lock().expect("index").served(action, now);
        self.db.send(Op::Served(*action, now));
    }

    /// GetActionResult's answer for a relay, with the blobs a client reads next on a hit while they fit in `budget`
    /// bytes, which it takes them from: the Trees of the result's output directories, and its stdout and stderr when
    /// they are small (buck2 shows a cached action's warnings). None when there is no result. `served` as for
    /// `serve_result`.
    pub async fn result_with_blobs(
        &self,
        action: &Key,
        served: bool,
        budget: &mut u64,
    ) -> Option<relay::ResultWithBlobs> {
        let result = self.serve_result(action, served).await?;
        let trees = result
            .output_directories
            .iter()
            .filter_map(|directory| directory.tree_digest.as_ref());
        let printed = [&result.stdout_digest, &result.stderr_digest]
            .into_iter()
            .flatten()
            .filter(|digest| digest.size_bytes <= PRINTED_BLOB as i64);
        let mut blobs = Vec::new();
        for digest in trees.chain(printed) {
            let Ok(key) = Key::from_digest(digest) else {
                continue;
            };
            if key.size > *budget || key.is_empty_blob() {
                continue;
            }
            if let Some(data) = self.read(&key).await {
                *budget -= key.size;
                blobs.push(relay::Blob {
                    digest: Some(key.digest()),
                    data,
                });
            }
        }
        Some(relay::ResultWithBlobs {
            action_digest: Some(action.digest()),
            result: Some(result),
            blobs,
        })
    }

    /// The actions whose results a relay preloads: the current ones a client was given within the window, the oldest
    /// stored first.
    pub fn preloaded(&self) -> Vec<Key> {
        let since = self.now().saturating_sub(self.config.window);
        self.index.lock().expect("index").preload(since)
    }

    /// Marks the outputs of a result an Execute returned used, since the client now believes them held.
    pub fn vouch_result(&self, action: Option<&Key>, result: &re::ActionResult) {
        let stored = action.and_then(|action| {
            let index = self.index.lock().expect("index");
            index.result(action).map(|entry| entry.outputs.clone())
        });
        let outputs = stored.unwrap_or_else(|| {
            result
                .output_files
                .iter()
                .filter_map(|file| file.digest.as_ref())
                .chain(
                    result
                        .output_directories
                        .iter()
                        .filter_map(|directory| directory.tree_digest.as_ref()),
                )
                .filter_map(|digest| Key::from_digest(digest).ok())
                .collect()
        });
        self.use_blobs(&outputs);
        if let Some(action) = action {
            self.mark_served(action);
        }
    }

    /// The directories under `root`, breadth first.
    pub async fn tree(&self, root: Key) -> Result<Vec<re::Directory>, Status> {
        let mut directories = Vec::new();
        let mut queue = VecDeque::from([root]);
        let mut seen = HashSet::new();
        while let Some(key) = queue.pop_front() {
            if !seen.insert(key) {
                continue;
            }
            let directory: re::Directory = self
                .read_message(&key)
                .await
                .ok_or_else(|| Status::not_found(format!("the directory {key:?} is not held")))?;
            for child in &directory.directories {
                queue.push_back(Key::from_option(child.digest.as_ref())?);
            }
            directories.push(directory);
        }
        Ok(directories)
    }

    /// Drops blobs, and the results naming them, while the blobs fill more than `max_bytes`, down to 98% of it.
    pub fn evict(&self) {
        let max = self.config.max_bytes;
        let target = max - max / 50;
        if self.index.lock().expect("index").total_bytes() <= max {
            return;
        }
        loop {
            let now = self.now();
            let mut index = self.index.lock().expect("index");
            // A few hundred at a time, so requests waiting on the lock are not held up for long.
            let evicted = index.evict(now, self.config.window, target, 256);
            for key in &evicted.blobs {
                if let Err(error) = std::fs::remove_file(self.path(key))
                    && error.kind() != io::ErrorKind::NotFound
                {
                    tracing::error!("could not remove {key:?}: {error}");
                }
                self.db.send(Op::Forget(*key));
            }
            for action in &evicted.results {
                let _ = std::fs::remove_file(path_in(&self.ac, action));
                self.db.send(Op::ForgetResult(*action));
            }
            let done = evicted.blobs.is_empty() || index.total_bytes() <= target;
            drop(index);
            for tier in TIERS {
                let (blobs, bytes) = evicted.per_tier[tier as usize];
                Metrics::add(&self.metrics.evicted_blobs[tier as usize], blobs);
                Metrics::add(&self.metrics.evicted_bytes[tier as usize], bytes);
            }
            Metrics::add(&self.metrics.results_dropped, evicted.results.len() as u64);
            Metrics::add(&self.metrics.evicted_inside_window, evicted.inside_window);
            if evicted.inside_window > 0 {
                tracing::warn!(
                    "evicted {} blobs a client may still believe held: nothing older was left",
                    evicted.inside_window
                );
            }
            if done {
                return;
            }
        }
    }

    pub fn state(&self) -> State {
        let now = self.now();
        let since = now.saturating_sub(self.config.window);
        let index = self.index.lock().expect("index");
        State {
            bytes: TIERS.map(|tier| index.bytes(tier)),
            window_bytes: TIERS.map(|tier| index.bytes_since(tier, since)),
            oldest: TIERS.map(|tier| {
                index
                    .oldest(tier)
                    .map_or(0, |oldest| now.saturating_sub(oldest))
            }),
            max_bytes: self.config.max_bytes,
            blobs: index.blob_count() as u64,
            results: index.result_count() as u64,
            slots: index.slot_count() as u64,
        }
    }
}

/// A blob arriving in parts, written to a temporary file as it comes.
pub struct Upload {
    file: tokio::fs::File,
    path: PathBuf,
    hasher: Sha256,
    pub written: u64,
}

impl Upload {
    pub async fn append(&mut self, data: &[u8]) -> Result<(), Status> {
        self.file.write_all(data).await.map_err(internal)?;
        self.hasher.update(data);
        self.written += data.len() as u64;
        Ok(())
    }

    /// Checks that what arrived is `key` and stores it.
    pub async fn finish(mut self, store: &Store, key: Key) -> Result<(), Status> {
        self.file.flush().await.map_err(internal)?;
        drop(self.file);
        let arrived = Key {
            hash: self.hasher.finalize().into(),
            size: self.written,
        };
        if arrived != key {
            let _ = tokio::fs::remove_file(&self.path).await;
            return Err(Status::invalid_argument(format!(
                "the bytes sent for {key:?} are {arrived:?}"
            )));
        }
        if key.is_empty_blob() || store.use_blobs([&key]).is_empty() {
            let _ = tokio::fs::remove_file(&self.path).await;
            return Ok(());
        }
        store.commit(&self.path, key).await
    }

    /// Drops what arrived.
    pub async fn abandon(self) {
        drop(self.file);
        let _ = tokio::fs::remove_file(&self.path).await;
    }
}

fn path_in(directory: &Path, key: &Key) -> PathBuf {
    directory
        .join(format!("{:02x}", key.hash[0]))
        .join(key.file_name())
}

/// Every file named for a key under a sharded directory, with when it was written. Others, and blobs whose files
/// are not their size, are removed.
fn scan(directory: &Path) -> io::Result<HashMap<Key, Time>> {
    let mut found = HashMap::new();
    for shard in std::fs::read_dir(directory)? {
        let shard = shard?;
        if !shard.file_type()?.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(shard.path())? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let key = entry.file_name().to_str().and_then(Key::from_file_name);
            match key {
                Some(key) if directory.ends_with("ac") || metadata.len() == key.size => {
                    let written = metadata
                        .modified()
                        .ok()
                        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |since| since.as_secs());
                    found.insert(key, written);
                }
                _ => {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    Ok(found)
}

fn internal(error: io::Error) -> Status {
    Status::internal(error.to_string())
}
