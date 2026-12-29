//! Blobs and action results on disk, under the index's policy ([`crate::index`]).
//!
//! `DIR/cas/XX/HASH-SIZE` is each blob, or `HASH-SIZE.zst` compressed with zstd, as every blob of `COMPRESS_FROM`
//! bytes or more is written; `DIR/ac/XX/HASH-SIZE` is each action's result (an ActionResult message), and
//! `DIR/index.sqlite` the index: when each blob was last used, and each result's slot, when it was stored and the
//! blobs it names. A blob is written to `DIR/tmp` and renamed into place once its digest is checked, so a file in
//! place is whole. At startup the files are what is held: the index's rows for missing files go, files it lacks are
//! added as last used when they were written, and a result goes unless its outputs are all held. Whether a result is
//! stable is read from its outputs' paths then, so a change to `Config::stable_paths` applies to every result.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use prost::Message as _;
use sha2::{Digest as _, Sha256};
use tokio::{
    io::{AsyncReadExt as _, AsyncSeekExt as _, AsyncWriteExt as _},
    sync::{Notify, mpsc},
};
use tonic::Status;

use crate::{
    db::{Db, Op},
    index::{Index, Slot, Stored, TIERS, Time},
    key::Key,
    metrics::Metrics,
    proto::{re, relay},
    slot,
};

/// The largest stdout or stderr that comes with a result for a relay.
const PRINTED_BLOB: u64 = 64 << 10;

/// Blobs this large or larger are compressed: most of the bytes are linked binaries and libraries, which zstd makes a
/// third of their size.
const COMPRESS_FROM: u64 = 64 << 10;

/// zstd's level: fast enough to keep up with a busy server's writes on a fraction of a core.
const ZSTD_LEVEL: i32 = 3;

/// The most of a blob one ByteStream ReadResponse carries.
const READ_CHUNK: usize = 1 << 20;

pub struct Config {
    pub dir: PathBuf,
    /// Eviction starts when the blobs fill more than this, and goes on until they fill 98% of it.
    pub max_bytes: u64,
    /// The same for how many blobs there are: each takes one of the disk's inodes, and memory in the index.
    pub max_blobs: usize,
    /// How many of a slot's newest results are its current versions.
    pub keep_versions: usize,
    /// Seconds a blob is kept after a client was told it is held, unless the disk holds nothing older: as long as
    /// buck2 goes on believing it (projects/monorepo/guides/build_server.md).
    pub window: u64,
    /// A result is stable, and its current outputs evicted last, when an output's path has one of these in it, such
    /// as `third-party/`: what seldom changes between builds, and so is worth keeping for the next.
    pub stable_paths: Vec<String>,
}

impl Config {
    /// Whether a result's outputs are ones that seldom change.
    fn is_stable(&self, result: &re::ActionResult) -> bool {
        let paths = result.output_files.iter().map(|file| &file.path).chain(
            result
                .output_directories
                .iter()
                .map(|directory| &directory.path),
        );
        paths.into_iter().any(|path| {
            let path = format!("/{path}");
            self.stable_paths
                .iter()
                .any(|stable| path.contains(&format!("/{stable}")))
        })
    }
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
    pub bytes: [u64; 4],
    pub window_bytes: [u64; 4],
    pub oldest: [u64; 4],
    pub max_bytes: u64,
    /// The size of every blob held, uncompressed.
    pub blob_bytes: u64,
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
    /// Woken when a write takes the blobs past `max_bytes` or `max_blobs`.
    pub over: Notify,
}

impl Store {
    /// Opens the store in `config.dir`, making it if it is not there. What is over its size stays until [`Store::evict`].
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
            if let Some(&(_, stored)) = files.get(&key) {
                index.insert(key, last_used, stored);
                known.insert(key);
            } else {
                db.send(Op::Forget(key));
            }
        }
        for (key, (written, stored)) in files {
            if !known.contains(&key) {
                index.insert(key, written, stored);
                db.send(Op::Blob(key, written));
            }
        }
        let mut results = scan(&ac)?;
        for (action, slot, created, served, outputs) in loaded.results {
            let stable = std::fs::read(path_in(&ac, &action))
                .ok()
                .and_then(|data| re::ActionResult::decode(data.as_slice()).ok())
                .map(|result| config.is_stable(&result));
            if let Some(stable) = stable
                && results.remove(&action).is_some()
                && index
                    .put_result(action, slot, created, outputs, stable)
                    .is_ok()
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
            "holding {} blobs, {} bytes in {} on disk, and {} action results",
            index.blob_count(),
            index.blob_bytes(),
            index.total_bytes(),
            index.result_count()
        );
        Ok(Store {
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
        })
    }

    pub fn now(&self) -> Time {
        self.clock.now()
    }

    fn path(&self, key: &Key, stored: Stored) -> PathBuf {
        blob_path(&self.cas, key, stored.compressed)
    }

    /// Removes a blob's file, whichever way it was kept.
    fn remove_blob_file(&self, key: &Key) {
        for compressed in [false, true] {
            if let Err(error) = std::fs::remove_file(blob_path(&self.cas, key, compressed))
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::error!("could not remove {key:?}: {error}");
            }
        }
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

    /// Marks a blob used, as for `use_blobs`, returning how it is kept, or None (counted) if it is not held.
    fn use_blob(&self, key: &Key) -> Option<Stored> {
        let now = self.now();
        let stored = {
            let mut index = self.index.lock().expect("index");
            index.touch(key, now);
            index.stored(key)
        };
        match stored {
            Some(_) => self.db.send(Op::Touch(*key, now)),
            None => Metrics::add(&self.metrics.reads_missing, 1),
        }
        stored
    }

    /// `limit` bytes of a blob from `offset`, in parts of `READ_CHUNK` bytes, or None if it is not held. The blob
    /// must not be empty.
    pub async fn read_stream(
        &self,
        key: &Key,
        offset: u64,
        limit: u64,
    ) -> Option<mpsc::Receiver<Result<Vec<u8>, Status>>> {
        let stored = self.use_blob(key)?;
        let path = self.path(key, stored);
        let (sender, receiver) = mpsc::channel(4);
        if stored.compressed {
            let file = match std::fs::File::open(&path) {
                Ok(file) => file,
                Err(error) => {
                    self.lost(key, error);
                    Metrics::add(&self.metrics.reads_missing, 1);
                    return None;
                }
            };
            tokio::task::spawn_blocking(move || {
                if let Err(error) = send_decompressed(file, offset, limit, &sender) {
                    let _ = sender.blocking_send(Err(internal(error)));
                }
            });
        } else {
            let mut file = match tokio::fs::File::open(&path).await {
                Ok(file) => file,
                Err(error) => {
                    self.lost(key, error);
                    Metrics::add(&self.metrics.reads_missing, 1);
                    return None;
                }
            };
            tokio::spawn(async move {
                if let Err(error) = file.seek(io::SeekFrom::Start(offset)).await {
                    let _ = sender.send(Err(internal(error))).await;
                    return;
                }
                let mut left = limit;
                while left > 0 {
                    let mut data = vec![0; left.min(READ_CHUNK as u64) as usize];
                    if let Err(error) = file.read_exact(&mut data).await {
                        let _ = sender.send(Err(internal(error))).await;
                        return;
                    }
                    left -= data.len() as u64;
                    if sender.send(Ok(data)).await.is_err() {
                        return;
                    }
                }
            });
        }
        Metrics::add(&self.metrics.reads_found, 1);
        Metrics::add(&self.metrics.read_bytes, limit);
        Some(receiver)
    }

    /// A blob's bytes, or None if it is not held.
    pub async fn read(&self, key: &Key) -> Option<Vec<u8>> {
        if key.is_empty_blob() {
            return Some(Vec::new());
        }
        let stored = self.use_blob(key)?;
        let data = tokio::fs::read(self.path(key, stored)).await;
        let data = match data {
            Ok(data) if stored.compressed => {
                let size = key.size as usize;
                tokio::task::spawn_blocking(move || zstd::bulk::decompress(&data, size))
                    .await
                    .unwrap_or_else(|error| Err(io::Error::other(error)))
            }
            data => data,
        };
        match data {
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
        let stored = if compressed(&key) {
            let owned = data.to_vec();
            let data =
                tokio::task::spawn_blocking(move || zstd::bulk::compress(&owned, ZSTD_LEVEL))
                    .await
                    .map_err(|error| Status::internal(error.to_string()))?
                    .map_err(internal)?;
            let stored = Stored::file(data.len() as u64, true);
            tokio::fs::write(&temp, data).await.map_err(internal)?;
            stored
        } else {
            tokio::fs::write(&temp, data).await.map_err(internal)?;
            Stored::raw(&key)
        };
        self.commit(&temp, key, stored).await
    }

    /// Starts `key`, which arrives in parts (ByteStream's Write).
    pub async fn upload(&self, key: &Key) -> Result<Upload, Status> {
        let path = self.temp_path();
        let file = tokio::fs::File::create(&path).await.map_err(internal)?;
        let out = if compressed(key) {
            let file = file.into_std().await;
            Out::Compressed(Some(
                zstd::stream::write::Encoder::new(file, ZSTD_LEVEL).map_err(internal)?,
            ))
        } else {
            Out::Raw(file)
        };
        Ok(Upload {
            out,
            path,
            hasher: Sha256::new(),
            written: 0,
        })
    }

    /// Moves a checked file into place as `key`, kept as `stored`.
    async fn commit(&self, temp: &Path, key: Key, stored: Stored) -> Result<(), Status> {
        tokio::fs::rename(temp, self.path(&key, stored))
            .await
            .map_err(internal)?;
        let now = self.now();
        let over = {
            let mut index = self.index.lock().expect("index");
            if index.insert(key, now, stored) {
                self.db.send(Op::Blob(key, now));
                Metrics::add(&self.metrics.written_blobs, 1);
                Metrics::add(&self.metrics.written_bytes, key.size);
            } else {
                self.db.send(Op::Touch(key, now));
            }
            self.is_over(&index)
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
        let stable = self.config.is_stable(result);
        let temp = self.temp_path();
        tokio::fs::write(&temp, result.encode_to_vec())
            .await
            .map_err(internal)?;
        let now = self.now();
        let mut index = self.index.lock().expect("index");
        if let Err(missing) = index.put_result(action, slot, now, outputs.clone(), stable) {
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

    /// The actions whose results a relay preloads: the ones a client was given within the window, the one given most
    /// recently first.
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

    fn is_over(&self, index: &Index) -> bool {
        index.total_bytes() > self.config.max_bytes || index.blob_count() > self.config.max_blobs
    }

    /// Drops blobs, and the results naming them, once there are more than `max_bytes` or `max_blobs`, down to 98% of
    /// both.
    pub fn evict(&self) {
        let bytes = self.config.max_bytes - self.config.max_bytes / 50;
        let blobs = self.config.max_blobs - self.config.max_blobs / 50;
        if !self.is_over(&self.index.lock().expect("index")) {
            return;
        }
        loop {
            let now = self.now();
            let mut index = self.index.lock().expect("index");
            let locked = Instant::now();
            // A few hundred at a time, and the lock left alone for as long as it was held, or the requests waiting for
            // it would hardly ever get it before the next few hundred.
            let evicted = index.evict(now, self.config.window, bytes, blobs, 256);
            for key in &evicted.blobs {
                self.remove_blob_file(key);
                self.db.send(Op::Forget(*key));
            }
            for action in &evicted.results {
                let _ = std::fs::remove_file(path_in(&self.ac, action));
                self.db.send(Op::ForgetResult(*action));
            }
            let done = evicted.blobs.is_empty()
                || (index.total_bytes() <= bytes && index.blob_count() <= blobs);
            drop(index);
            let held = locked.elapsed();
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
            std::thread::sleep(held);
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
            blob_bytes: index.blob_bytes(),
            blobs: index.blob_count() as u64,
            results: index.result_count() as u64,
            slots: index.slot_count() as u64,
        }
    }
}

/// A blob arriving in parts, written to a temporary file as it comes, compressed as it comes if it is to be.
pub struct Upload {
    out: Out,
    path: PathBuf,
    hasher: Sha256,
    pub written: u64,
}

enum Out {
    Raw(tokio::fs::File),
    /// None only while a part is being compressed, or after it failed.
    Compressed(Option<zstd::stream::write::Encoder<'static, std::fs::File>>),
}

impl Upload {
    pub async fn append(&mut self, data: &[u8]) -> Result<(), Status> {
        match &mut self.out {
            Out::Raw(file) => file.write_all(data).await.map_err(internal)?,
            Out::Compressed(encoder) => {
                let mut taken = encoder
                    .take()
                    .ok_or_else(|| Status::internal("an earlier part failed"))?;
                let owned = data.to_vec();
                let (back, written) = tokio::task::spawn_blocking(move || {
                    let written = io::Write::write_all(&mut taken, &owned);
                    (taken, written)
                })
                .await
                .map_err(|error| Status::internal(error.to_string()))?;
                written.map_err(internal)?;
                *encoder = Some(back);
            }
        }
        self.hasher.update(data);
        self.written += data.len() as u64;
        Ok(())
    }

    /// Checks that what arrived is `key` and stores it.
    pub async fn finish(self, store: &Store, key: Key) -> Result<(), Status> {
        let stored = match self.out {
            Out::Raw(mut file) => {
                file.flush().await.map_err(internal)?;
                Stored::raw(&key)
            }
            Out::Compressed(encoder) => {
                let encoder = encoder.ok_or_else(|| Status::internal("an earlier part failed"))?;
                let length = tokio::task::spawn_blocking(move || -> io::Result<u64> {
                    let file = encoder.finish()?;
                    file.metadata().map(|metadata| metadata.len())
                })
                .await
                .map_err(|error| Status::internal(error.to_string()))?
                .map_err(internal)?;
                Stored::file(length, true)
            }
        };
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
        store.commit(&self.path, key, stored).await
    }

    /// Drops what arrived.
    pub async fn abandon(self) {
        drop(self.out);
        let _ = tokio::fs::remove_file(&self.path).await;
    }
}

/// Whether a blob is kept compressed: one of `COMPRESS_FROM` bytes or more. Every such blob is, even one that does
/// not get smaller, such as an archive, which zstd keeps as it is inside its frames at almost no cost.
fn compressed(key: &Key) -> bool {
    key.size >= COMPRESS_FROM
}

/// Sends `limit` bytes from `offset` of the compressed blob in `file`, until the receiver goes.
fn send_decompressed(
    file: std::fs::File,
    offset: u64,
    limit: u64,
    sender: &mpsc::Sender<Result<Vec<u8>, Status>>,
) -> io::Result<()> {
    let mut decoder = zstd::stream::read::Decoder::new(file)?;
    io::copy(&mut io::Read::take(&mut decoder, offset), &mut io::sink())?;
    let mut left = limit;
    while left > 0 {
        let mut data = vec![0; left.min(READ_CHUNK as u64) as usize];
        io::Read::read_exact(&mut decoder, &mut data)?;
        left -= data.len() as u64;
        if sender.blocking_send(Ok(data)).is_err() {
            break;
        }
    }
    Ok(())
}

fn path_in(directory: &Path, key: &Key) -> PathBuf {
    directory
        .join(format!("{:02x}", key.hash[0]))
        .join(key.file_name())
}

fn blob_path(cas: &Path, key: &Key, compressed: bool) -> PathBuf {
    let path = path_in(cas, key);
    if compressed {
        path.with_extension("zst")
    } else {
        path
    }
}

/// Every file named for a key under a sharded directory, with when it was written and how it is kept. Others, and
/// blobs kept as they are whose files are not their size, are removed.
fn scan(directory: &Path) -> io::Result<HashMap<Key, (Time, Stored)>> {
    let mut found = HashMap::new();
    for shard in std::fs::read_dir(directory)? {
        let shard = shard?;
        if !shard.file_type()?.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(shard.path())? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            let name = entry.file_name();
            let name = name.to_str().unwrap_or_default();
            let (name, compressed) = match name.strip_suffix(".zst") {
                Some(name) => (name, true),
                None => (name, false),
            };
            match Key::from_file_name(name) {
                Some(key)
                    if !found.contains_key(&key)
                        && (compressed
                            || directory.ends_with("ac")
                            || metadata.len() == key.size) =>
                {
                    let written = metadata
                        .modified()
                        .ok()
                        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |since| since.as_secs());
                    let stored = Stored::file(metadata.len(), compressed);
                    found.insert(key, (written, stored));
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
