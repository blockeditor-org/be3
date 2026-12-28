use std::{
    collections::HashMap,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, RwLock},
    time::Duration,
};

use be_lib_parts::Hash;

use crate::StoreError;

pub trait ObjectStore: Send + Sync {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError>;

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError>;

    fn has(&self, hash: Hash) -> Result<bool, StoreError>;

    fn remove(&self, hash: Hash) -> Result<(), StoreError>;

    /// Makes `objects` durable, those this store holds. An object has to be synced before anyone
    /// else is told it exists, or a crash can lose an object others already name: `Peer::push`
    /// syncs before it uploads, and the server syncs a `PutObjects` before it answers. A
    /// `FileStore` has one `syncfs` for all it wrote on Linux and Android, which tells of a failed
    /// write only since Linux 5.8, and once. Elsewhere it syncs each file and, on another Unix,
    /// the directories naming it; a WASI guest is told of no other than files. So whoever has many
    /// to sync there lets other work in between them.
    fn sync(&self, objects: &[Hash]) -> Result<(), StoreError> {
        let _ = objects;
        Ok(())
    }

    fn len(&self, hash: Hash) -> Result<Option<usize>, StoreError> {
        Ok(self.get(hash)?.map(|bytes| bytes.len()))
    }

    /// Which objects this is, the same for every handle on them (a clone, or a `FileStore`
    /// opened on the same directory) and for none other: the vaults over one store share what
    /// their part writers left unnamed (`Unnamed`), and be-block-client keeps it per store
    /// (`RefsDb::unnamed`). None for a store that cannot tell: a vault over it never collects
    /// (`Vault::collect`), since it cannot know which vaults share what it noted.
    fn identity(&self) -> Option<Vec<u8>> {
        None
    }
}

#[derive(Clone)]
pub struct MemoryStore {
    objects: Arc<RwLock<HashMap<Hash, Vec<u8>>>>,
    /// Its `identity`, which its clones share.
    id: uuid::Uuid,
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self {
            objects: Arc::default(),
            id: uuid::Uuid::new_v4(),
        }
    }
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.objects.read().unwrap().len()
    }

    pub fn total_bytes(&self) -> usize {
        self.objects
            .read()
            .unwrap()
            .values()
            .map(Vec::len)
            .sum::<usize>()
    }

    pub fn hashes(&self) -> Vec<Hash> {
        let mut hashes: Vec<_> = self.objects.read().unwrap().keys().copied().collect();
        hashes.sort_unstable();
        hashes
    }
}

impl ObjectStore for MemoryStore {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        let hash = Hash::of(bytes);
        self.objects
            .write()
            .unwrap()
            .entry(hash)
            .or_insert_with(|| bytes.to_vec());
        Ok(hash)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.objects.read().unwrap().get(&hash).cloned())
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        Ok(self.objects.read().unwrap().contains_key(&hash))
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.objects.write().unwrap().remove(&hash);
        Ok(())
    }

    fn identity(&self) -> Option<Vec<u8>> {
        Some(self.id.as_bytes().to_vec())
    }
}

/// `put` writes atomically (a temporary file renamed into place) but does not wait for the
/// disk; see `ObjectStore::sync`. A torn object left by a crash fails its hash on reading and
/// is dropped.
#[derive(Clone)]
pub struct FileStore {
    root: PathBuf,
    /// None for a cache (`open_cache`), whose writes are never synced.
    unsynced: Option<Arc<Mutex<Unsynced>>>,
}

/// What is not known to be durable. What another process wrote may never have been synced, so it
/// is not either until a sync of this one's.
#[derive(Default)]
pub(crate) struct Unsynced {
    writes: u64,
    /// What was written and not synced since, each with the number of its last write.
    files: HashMap<Hash, u64>,
    /// Whether everything here before this process was is synced.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    began: bool,
    /// What this process synced.
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    synced: std::collections::HashSet<Hash>,
    /// The `syncfs` calls made, for the tests that count them.
    #[cfg(test)]
    pub(crate) calls: usize,
}

impl FileStore {
    /// A store whose `sync` makes what it wrote durable, unless `BE3_NO_FSYNC` is set, as
    /// projects/monorepo/crates/be-tool-run-test sets it for every test: a test's files die with it, and on the
    /// build server a `syncfs` flushes the writes of every action running beside it.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        static SYNCS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let syncs = *SYNCS.get_or_init(|| std::env::var_os("BE3_NO_FSYNC").is_none());
        Self::opened(root.into(), syncs.then(Arc::default))
    }

    /// A store for copies kept elsewhere too, such as be-server's cache in front of a bucket:
    /// `sync` does nothing and nothing is remembered for it, so a crash may lose or tear what
    /// was written (a torn object reads as missing, as in any `FileStore`).
    pub fn open_cache(root: impl Into<PathBuf>) -> Result<Self, StoreError> {
        Self::opened(root.into(), None)
    }

    pub(crate) fn opened(
        root: PathBuf,
        unsynced: Option<Arc<Mutex<Unsynced>>>,
    ) -> Result<Self, StoreError> {
        fs::create_dir_all(&root)?;
        let store = Self { root, unsynced };
        store.remove_abandoned_writes()?;
        Ok(store)
    }

    fn remove_abandoned_writes(&self) -> Result<(), StoreError> {
        for shard in fs::read_dir(&self.root)? {
            let shard = shard?;
            if !shard.file_type()?.is_dir() {
                continue;
            }
            for entry in fs::read_dir(shard.path())? {
                let entry = entry?;
                let abandoned = entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "partial")
                    && entry
                        .metadata()?
                        .modified()?
                        .elapsed()
                        .is_ok_and(|age| age >= ABANDONED_WRITE_AGE);
                if abandoned {
                    remove_if_present(&entry.path())?;
                }
            }
        }
        Ok(())
    }

    /// Every object the store holds, in no order. It reads every shard, so it is for one-time
    /// maintenance, never a request.
    pub fn hashes(&self) -> Result<Vec<Hash>, StoreError> {
        let mut hashes = Vec::new();
        for shard in fs::read_dir(&self.root)? {
            let shard = shard?;
            if !shard.file_type()?.is_dir() {
                continue;
            }
            let prefix = shard.file_name().to_string_lossy().into_owned();
            for entry in fs::read_dir(shard.path())? {
                let name = entry?.file_name().to_string_lossy().into_owned();
                if let Some(hash) = Hash::from_hex(&format!("{prefix}{name}")) {
                    hashes.push(hash);
                }
            }
        }
        Ok(hashes)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, hash: Hash) -> PathBuf {
        let hex = hash.to_hex();
        self.root.join(&hex[..2]).join(&hex[2..])
    }
}

impl ObjectStore for FileStore {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        let hash = Hash::of(bytes);
        let path = self.path(hash);
        match fs::metadata(&path) {
            Ok(held) if held.len() == bytes.len() as u64 => return Ok(hash),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let directory = path.parent().ok_or(StoreError::InvalidPath)?;
        fs::create_dir_all(directory)?;
        let temporary = directory.join(format!("{}.partial", uuid::Uuid::new_v4()));
        fs::File::create(&temporary)?.write_all(bytes)?;
        let Some(unsynced) = &self.unsynced else {
            fs::rename(&temporary, &path)?;
            return Ok(hash);
        };
        // Whoever finds the object here finds it unsynced.
        let mut unsynced = unsynced.lock().unwrap_or_else(PoisonError::into_inner);
        fs::rename(&temporary, &path)?;
        unsynced.writes += 1;
        let write = unsynced.writes;
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        unsynced.synced.remove(&hash);
        unsynced.files.insert(hash, write);
        Ok(hash)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        let path = self.path(hash);
        match fs::read(&path) {
            Ok(bytes) if Hash::of(&bytes) == hash => Ok(Some(bytes)),
            Ok(_) => {
                remove_if_present(&path)?;
                Ok(None)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        Ok(self.path(hash).try_exists()?)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        let path = self.path(hash);
        let Some(unsynced) = &self.unsynced else {
            return remove_if_present(&path);
        };
        // Held till it is gone, so that one put again meanwhile stays noted.
        let mut unsynced = unsynced.lock().unwrap_or_else(PoisonError::into_inner);
        remove_if_present(&path)?;
        unsynced.files.remove(&hash);
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        unsynced.synced.remove(&hash);
        Ok(())
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn sync(&self, objects: &[Hash]) -> Result<(), StoreError> {
        use std::os::fd::AsRawFd;
        let Some(unsynced) = &self.unsynced else {
            return Ok(());
        };
        let lock = || unsynced.lock().unwrap_or_else(PoisonError::into_inner);
        let through = {
            let unsynced = lock();
            let written = |hash| unsynced.files.contains_key(hash);
            if objects.is_empty() || unsynced.began && !objects.iter().any(written) {
                return Ok(());
            }
            unsynced.writes
        };
        let directory = fs::File::open(&self.root)?;
        // unsafe(ffi)
        if unsafe { libc::syncfs(directory.as_raw_fd()) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        // Until here another `sync` of them syncs them itself.
        let mut unsynced = lock();
        unsynced.files.retain(|_, write| *write > through);
        unsynced.began = true;
        #[cfg(test)]
        {
            unsynced.calls += 1;
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    fn sync(&self, objects: &[Hash]) -> Result<(), StoreError> {
        let Some(unsynced) = &self.unsynced else {
            return Ok(());
        };
        let lock = || unsynced.lock().unwrap_or_else(PoisonError::into_inner);
        let mut directories = std::collections::BTreeSet::new();
        let mut synced = Vec::new();
        for hash in objects {
            let path = self.path(*hash);
            let written = {
                let unsynced = lock();
                if unsynced.synced.contains(hash) {
                    continue;
                }
                unsynced.files.get(hash).copied()
            };
            match fs::OpenOptions::new().write(true).open(&path) {
                Ok(file) => file.sync_all()?,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            }
            directories.insert(self.root.clone());
            directories.extend(path.parent().map(Path::to_owned));
            synced.push((*hash, written));
        }
        for directory in directories {
            sync_directory(&directory)?;
        }
        let mut unsynced = lock();
        for (hash, written) in synced {
            if unsynced.files.get(&hash).copied() == written {
                unsynced.files.remove(&hash);
                unsynced.synced.insert(hash);
            }
        }
        Ok(())
    }

    fn len(&self, hash: Hash) -> Result<Option<usize>, StoreError> {
        match fs::metadata(self.path(hash)) {
            Ok(metadata) => Ok(Some(usize::try_from(metadata.len()).unwrap_or(usize::MAX))),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
    /// Its directory, as the filesystem resolves it.
    fn identity(&self) -> Option<Vec<u8>> {
        let root = fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        Some(root.into_os_string().into_encoded_bytes())
    }
}

const ABANDONED_WRITE_AGE: Duration = Duration::from_secs(60 * 60);

fn remove_if_present(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
fn sync_directory(directory: &Path) -> Result<(), StoreError> {
    fs::File::open(directory)?.sync_all()?;
    Ok(())
}

#[cfg(not(unix))]
fn sync_directory(_directory: &Path) -> Result<(), StoreError> {
    Ok(())
}

impl<S: ObjectStore + ?Sized> ObjectStore for Arc<S> {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        (**self).put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        (**self).get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        (**self).has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        (**self).remove(hash)
    }

    fn sync(&self, objects: &[Hash]) -> Result<(), StoreError> {
        (**self).sync(objects)
    }

    fn len(&self, hash: Hash) -> Result<Option<usize>, StoreError> {
        (**self).len(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        (**self).identity()
    }
}
