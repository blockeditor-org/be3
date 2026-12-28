//! The code cache: what V8 optimised of a module, kept on the device so a later start loads it
//! instead of compiling it again.
//!
//! V8 serializes only optimised (TurboFan) code, and takes back only what was serialized under
//! the same V8 and the same flags, so an entry is what a session tiered up, written as it runs
//! (every `PERSIST_EVERY`, less often while a write finds nothing new, but while the host rests, and
//! on `persist`), and found under the V8
//! version, a hash of the process's flags, the host's build and a checksum of the module. A
//! missing, stale or corrupt entry costs nothing but the compile it would have saved: `read`
//! refuses one that is not whole or not the module's (V8 trusts what it is handed past its
//! header), and V8 one from another V8, flags or CPU. Entries are written to a temporary file,
//! synced and renamed, so a reader never sees half of one.
//!
//! Every module a start loads is checksummed, 75 MB of libraries among them, so the checksum is one
//! made to be fast (`checksum`): it tells a damaged file from a whole one, and one build's module
//! from another's. A name a guest had a say in has a SHA-256 of that beside it (`entry`).
//!
//! Each build of the host has a directory of its own, as the next one's modules are mostly others.
//! What a new build starts with it takes from the one before it, the code of the modules that did
//! not change, and then removes that one's directory (`place`, `prune`). An app not opened by then
//! starts without its code, as which entries are its is known only by reading its modules.
//!
//! Each write also gives back the memory compiling and serializing freed.
//!
//! Nothing is precompiled: the cache is filled on the device by running, never by the build or
//! shipped. The host tests keep none: a shared host keeps what it compiled in memory instead
//! (`engine::keep_compiled`).

use std::{
    cell::RefCell,
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::Duration,
};

use crate::engine::{Compiled, Module};
use crate::kept_pipelines::{KeptPipelines, Pipelines};

/// How long after one write the next comes, doubled up to `PERSIST_AT_MOST` by each it brings that
/// finds V8 optimised nothing since: only serializing every module tells. A module compiled starts it
/// over.
const PERSIST_EVERY: Duration = Duration::from_secs(20);
const PERSIST_AT_MOST: Duration = Duration::from_secs(5 * 60);

/// The longest an exiting host waits for the cache's thread to write.
const PERSIST_AT_EXIT: Duration = Duration::from_secs(5);

/// A module compiled through the cache.
#[derive(Clone)]
struct Kept {
    /// None once nothing but the cache held it: it is written no more.
    module: Option<Module>,
    path: PathBuf,
    /// The size of what was last written to `path`, or was found there.
    written: usize,
    /// Whether it was loaded from there rather than compiled.
    loaded: bool,
    /// The name of the thread that had it compiled first (`CodeKept::guest`).
    guest: String,
}

/// What the cache knows of a module compiled since the process started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeKept {
    /// The guest that had it compiled first, as its thread was named: one its host runs on its own
    /// thread, the root, is `main`. A library's is one of those linked against it.
    pub guest: String,
    /// Whether it was loaded from the cache rather than compiled.
    pub loaded: bool,
    /// The bytes of optimised code last written of it, or loaded: 0 while none was.
    pub optimised: usize,
}

/// Each module the cache holds, in the order they were compiled: none without a cache.
pub fn code_kept() -> Vec<CodeKept> {
    let Some(cache) = CACHE.get() else {
        return Vec::new();
    };
    lock(&cache.modules)
        .iter()
        .map(|kept| CodeKept {
            guest: kept.guest.clone(),
            loaded: kept.loaded,
            optimised: kept.written,
        })
        .collect()
}

struct Cache {
    /// Holds a directory of entries (`entries`) for each build that has not been pruned, and the
    /// pipelines kept for them all (`keep_pipelines`).
    directory: PathBuf,
    build: String,
    /// Each module compiled since the process started, once by its entry's path.
    modules: Mutex<Vec<Kept>>,
    /// The entries whose modules are being compiled, so two threads compiling the same bytes share
    /// one module rather than each deserializing its own.
    compiling: Mutex<BTreeSet<PathBuf>>,
    compiled: Condvar,
    /// The pipelines the driver compiled, on a system whose drivers keep none.
    pipelines: Mutex<Option<KeptPipelines>>,
    asked: Mutex<Asked>,
    changed: Condvar,
}

impl Cache {
    /// The directory of entries this build reads, under this V8 with these flags.
    fn entries(&self) -> PathBuf {
        self.directory.join(format!(
            "{}-{}-{}",
            v8::V8::get_version(),
            crate::engine::flags_hash(),
            &be_wasm_dylink::identity(self.build.as_bytes())[..16]
        ))
    }
}

/// What is asked of the cache's thread.
#[derive(Default)]
struct Asked {
    /// Writes asked of it, and writes it finished.
    writes: u64,
    done: u64,
    /// Whether it writes only when asked (`rest_cache`).
    resting: bool,
    /// Whether a module was compiled since the thread last looked (`remember`).
    compiled: bool,
}

static CACHE: OnceLock<Cache> = OnceLock::new();

/// Done once the cache's thread has started, which it does with the first module remembered.
static WRITING: std::sync::Once = std::sync::Once::new();

/// Keeps optimised code under `directory`, a directory of the device's own, apart from any data.
/// Set once, before any module is compiled. `build` names the build of the host this is.
pub fn cache_code_in(directory: PathBuf, build: &str) {
    let _ = CACHE.set(Cache {
        directory,
        build: build.to_owned(),
        modules: Mutex::new(Vec::new()),
        compiling: Mutex::default(),
        compiled: Condvar::new(),
        pipelines: Mutex::default(),
        asked: Mutex::default(),
        changed: Condvar::new(),
    });
}

/// Starts the cache's thread, which writes as `PERSIST_EVERY` says and when `persist` asks, from a
/// thread that has compiled: on a CPU with memory protection keys V8 guards its code with a key it
/// allocates as it starts, and a thread only has the rights of the thread that made it, so one
/// made before V8 started (perhaps the one exiting) faults on the first read of its code.
fn start_writing(cache: &'static Cache) {
    WRITING.call_once(|| {
        std::thread::Builder::new()
            .name("wasm code cache".to_owned())
            .spawn(move || {
                be_wasm_thread_priority::background();
                let mut done = 0;
                let mut pruned = false;
                let mut ran = false;
                let mut every = PERSIST_EVERY;
                loop {
                    let mut timed = false;
                    let mut asked = lock(&cache.asked);
                    while asked.writes == done {
                        if std::mem::take(&mut asked.compiled) {
                            every = PERSIST_EVERY;
                        }
                        if asked.resting {
                            asked = (cache.changed.wait(asked))
                                .unwrap_or_else(|held| held.into_inner());
                            continue;
                        }
                        let (held, waited) = (cache.changed.wait_timeout(asked, every))
                            .unwrap_or_else(|held| held.into_inner());
                        asked = held;
                        if waited.timed_out() {
                            timed = true;
                            ran = true;
                            break;
                        }
                    }
                    let writes = asked.writes;
                    drop(asked);
                    every = match write_all(cache) {
                        true => PERSIST_EVERY,
                        false if timed => (every * 2).min(PERSIST_AT_MOST),
                        false => every,
                    };
                    // Not before it ran for a while, by when what was open at the start is again.
                    if ran && !std::mem::replace(&mut pruned, true) {
                        prune(&cache.directory, &cache.entries());
                    }
                    done = writes;
                    lock(&cache.asked).done = done;
                    cache.changed.notify_all();
                }
            })
            .ok();
    });
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|held| held.into_inner())
}

/// Writes what V8 has optimised since the last write, for every module this process compiled,
/// on the cache's thread, waiting at most `PERSIST_AT_EXIT` for it.
pub fn persist() {
    // With no thread, nothing was remembered, and there is nothing to write.
    let (Some(cache), true) = (CACHE.get(), WRITING.is_completed()) else {
        return;
    };
    let mut asked = lock(&cache.asked);
    asked.writes += 1;
    let wanted = asked.writes;
    cache.changed.notify_all();
    let _ = cache
        .changed
        .wait_timeout_while(asked, PERSIST_AT_EXIT, |asked| asked.done < wanted);
}

/// Whether the host rests, in the background: the cache is written once more as it begins to, as
/// the process may be ended there, and not again before it is back, when little runs and nothing
/// should wake the device.
pub fn rest_cache(resting: bool) {
    let Some(cache) = CACHE.get() else {
        return;
    };
    let mut asked = lock(&cache.asked);
    if asked.resting != resting {
        asked.resting = resting;
        asked.writes += u64::from(resting);
        cache.changed.notify_all();
    }
}

/// Whether V8 had optimised more of a module than was written.
fn write_all(cache: &Cache) -> bool {
    let mut wrote = false;
    // Serialized apart from the lock, which every compile through the cache takes.
    let modules = lock(&cache.modules).clone();
    for kept in modules {
        let Kept {
            module: Some(module),
            path,
            written,
            ..
        } = kept
        else {
            continue;
        };
        let Some(mut bytes) = serialized(&module.module) else {
            continue;
        };
        fresh_budgets(&mut bytes, module.shape.functions);
        if bytes.len() <= written || write(&path, &bytes).is_err() {
            continue;
        }
        if let Some(entry) = lock(&cache.modules)
            .iter_mut()
            .find(|held| (held.module.as_ref()).is_some_and(|held| Arc::ptr_eq(held, &module)))
        {
            entry.written = bytes.len();
        }
        wrote = true;
    }
    if let Some(pipelines) = lock(&cache.pipelines).as_mut() {
        pipelines.write();
    }
    // A module only the cache holds is written for the last time: a later compile of its bytes
    // reads the entry.
    for kept in lock(&cache.modules).iter_mut() {
        kept.module.take_if(|module| Arc::strong_count(module) == 1);
    }
    give_back_freed_memory();
    wrote
}

/// Hands the system what malloc holds of freed memory. Compiling and serializing free buffers of
/// tens of megabytes on V8's threads, and glibc keeps those pages in each thread's arena for good.
/// It locks an arena at a time, 3 ms the slowest after a cold start (10 ms in all) and under 1 ms
/// the main thread's, so it runs here and not in a frame. Android's allocator gives back by
/// itself.
pub(crate) fn give_back_freed_memory() {
    // unsafe(ffi)
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}

/// V8's default tiering budget (`--wasm-tiering-budget`).
const TIERING_BUDGET: u32 = 13_000_000;

/// Gives every function in a serialized module a fresh tiering budget. V8 ends the entry with what
/// is left of each defined function's budget, as a little-endian `u32`, and takes it back as it
/// loads; left as the session spent it, every function hot then is optimised early in each later
/// start, needed or not. The layout is V8 152.2.0's (`WriteTieringBudget`, last in
/// `NativeModuleSerializer::Write`, wasm-serialization.cc); check it again with each new V8.
fn fresh_budgets(bytes: &mut [u8], functions: usize) {
    let Some(start) = bytes.len().checked_sub(functions * 4) else {
        return;
    };
    for budget in bytes[start..].as_chunks_mut::<4>().0 {
        budget.copy_from_slice(&TIERING_BUDGET.to_le_bytes());
    }
}

/// What starts an entry: then the name of its file and the payload's checksum, then the payload V8
/// serialized. V8 checks only its own header and reads the rest unchecked (it trusts the
/// embedder), so a truncated, corrupt or misnamed entry is refused here, before V8 sees it. The
/// cache trusts whoever can write to its directory, as a browser's code cache does: the
/// directory is the user's own (made 0700), never one a guest names.
const MAGIC: &[u8; 8] = b"be3-v8c\0";
const HEADER: usize = MAGIC.len() + 64 + CHECKSUM;

/// The bytes of a `checksum`.
const CHECKSUM: usize = 32;

/// What tells `bytes` from damaged or other ones, in hex: not from ones made to have the same.
pub(crate) fn checksum(bytes: &[u8]) -> String {
    format!("{:032x}", xxhash_rust::xxh3::xxh3_128(bytes))
}

/// Refuses the library `identity` whose bytes are not the ones it is named by.
pub(crate) fn check_library(bytes: &[u8], identity: &str) -> Result<(), String> {
    match CACHE.get() {
        Some(cache) => check_library_in(&cache.entries(), bytes, identity),
        None => be_wasm_dylink::check_library(bytes, identity),
    }
}

/// `check_library` with a cache in `directory`. The library is hashed at the first start that
/// reads it, and its checksum kept for each later one to know it by: a file shipped with the host
/// is changed by damage or by whoever could change the host itself.
pub(crate) fn check_library_in(
    directory: &Path,
    bytes: &[u8],
    identity: &str,
) -> Result<(), String> {
    let known = place(directory, &format!("{identity}.library"));
    let found = checksum(bytes);
    if read(&known).as_deref() == Some(found.as_bytes()) {
        return Ok(());
    }
    be_wasm_dylink::check_library(bytes, identity)?;
    // Unwritten, the next start hashes it as this one did.
    let _ = write(&known, found.as_bytes());
    Ok(())
}

/// What an entry's path names: its file stem.
fn named(path: &Path) -> Option<&str> {
    path.file_stem()?.to_str()
}

pub(crate) fn write(path: &Path, payload: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let module = named(path).ok_or(std::io::ErrorKind::InvalidInput)?;
    if let Some(parent) = path.parent() {
        create_private(parent)?;
    }
    let temporary = path.with_extension(format!("{}.part", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(MAGIC)?;
        file.write_all(module.as_bytes())?;
        file.write_all(checksum(payload).as_bytes())?;
        file.write_all(payload)?;
        // Durable before it is named, so a crash leaves the old entry or the whole new one.
        file.sync_all()
    })()
    .and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Creates `directory` and those above it, each only its owner may enter.
fn create_private(directory: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(directory)
}

/// The payload of the entry at `path`, if it is whole and is the one for the module it names.
pub(crate) fn read(path: &Path) -> Option<Vec<u8>> {
    let module = named(path)?;
    let entry = std::fs::read(path).ok()?;
    let (header, payload) = entry.split_at_checked(HEADER)?;
    let (magic, hashes) = header.split_at(MAGIC.len());
    let (named_module, payload_hash) = hashes.split_at(64);
    (magic == MAGIC
        && named_module == module.as_bytes()
        && payload_hash == checksum(payload).as_bytes())
    .then(|| payload.to_vec())
}

/// Where the entry `name` lives in `current`. One that is not there yet is taken from another
/// build's directory beside it, of the same V8 and flags, whose names differ only at the end.
pub(crate) fn place(current: &Path, name: &str) -> PathBuf {
    let path = current.join(name);
    let of_this_v8 = (current.file_name())
        .and_then(|name| name.to_str()?.rsplit_once('-'))
        .map(|(of, _)| format!("{of}-"));
    let (Some(of_this_v8), Some(directory), false) = (of_this_v8, current.parent(), path.exists())
    else {
        return path;
    };
    for other in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let theirs = other.path().join(name);
        if other.file_name().to_string_lossy().starts_with(&of_this_v8)
            && theirs.exists()
            && create_private(current).is_ok()
            && std::fs::rename(theirs, &path).is_ok()
        {
            break;
        }
    }
    path
}

/// The directory of the pipelines the driver compiled, beside those of the builds.
pub(crate) const PIPELINES: &str = "pipelines";

/// Removes what other builds, V8 versions or flags left beside `current`.
pub(crate) fn prune(directory: &Path, current: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let kept = path == current || entry.file_name() == PIPELINES;
        if !kept && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

/// Where the entry for a module with these bytes lives, when there is a cache. `made_of` is what
/// they were made of besides: a checked library, by its identity, `bytes` being what is new in it,
/// and what a guest had a say in, whose choice could else be made to have another module's checksum.
pub(crate) fn entry(bytes: &[u8], made_of: &str) -> Option<PathBuf> {
    let cache = CACHE.get()?;
    let module = be_wasm_dylink::identity(format!("{made_of} {}", checksum(bytes)).as_bytes());
    Some(place(&cache.entries(), &format!("{module}.v8")))
}

/// Keeps the pipelines `made` keeps in a directory beside those of the builds: they are the
/// driver's, so they outlast an update. Written with the modules; none without a cache.
pub(crate) fn keep_pipelines(
    made: impl FnOnce(&Path) -> Option<KeptPipelines>,
) -> Option<Pipelines> {
    let cache = CACHE.get()?;
    let kept = made(&cache.directory.join(PIPELINES))?;
    let pipelines = kept.pipelines();
    *lock(&cache.pipelines) = Some(kept);
    Some(pipelines)
}

/// Holds every other compile of the entry `path` off until what it returns drops.
pub(crate) fn compiling(path: &Path) -> Option<Compiling> {
    let cache = CACHE.get()?;
    let held = |compiling: &mut BTreeSet<PathBuf>| compiling.contains(path);
    let mut compiling = (cache.compiled)
        .wait_while(lock(&cache.compiling), held)
        .unwrap_or_else(|held| held.into_inner());
    compiling.insert(path.to_owned());
    Some(Compiling(cache, path.to_owned()))
}

pub(crate) struct Compiling(&'static Cache, PathBuf);

impl Drop for Compiling {
    fn drop(&mut self) {
        lock(&self.0.compiling).remove(&self.1);
        self.0.compiled.notify_all();
    }
}

/// The module already compiled from bytes whose entry is `path`, if any. Each compile of the same
/// bytes must be handed that one: V8 shares one compiled module between compiles of the same
/// bytes only when it compiles them itself, so a second module deserialized from the entry would
/// be optimised again, apart, function by function.
pub(crate) fn compiled(path: &Path) -> Option<Module> {
    lock(&CACHE.get()?.modules)
        .iter()
        .find(|kept| kept.path == path)
        .and_then(|kept| kept.module.clone())
}

/// Remembers a module compiled from bytes whose entry is `path`, to persist what it optimises.
/// `found` is the size of the entry V8 took, which a write must outgrow, or 0 when it took none.
pub(crate) fn remember(module: &Arc<Compiled>, path: PathBuf, found: usize) {
    if let Some(cache) = CACHE.get() {
        start_writing(cache);
        let mut modules = lock(&cache.modules);
        modules.retain(|kept| kept.path != path);
        modules.push(Kept {
            module: Some(Arc::clone(module)),
            path,
            written: found,
            loaded: found > 0,
            guest: std::thread::current().name().unwrap_or("main").to_owned(),
        });
        drop(modules);
        lock(&cache.asked).compiled = true;
        cache.changed.notify_all();
    }
}

thread_local! {
    /// The entry the next caching callback on this thread hands V8.
    static CACHED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

// unsafe(ffi)
unsafe extern "C" fn hand_cached(interface: *mut v8::ModuleCachingInterface) {
    // V8 hands the callback the compilation's caching interface for the length of the call.
    // unsafe(ffi)
    let interface = unsafe { &mut *interface };
    CACHED.with(|cached| {
        interface.set_cached_compiled_module_bytes(&cached.borrow());
    });
}

/// Compiles the module `parts` make with `cached`, a serialized entry V8 takes in place of
/// compiling where it matches and compiles the bytes where it does not, waiting for V8 to finish.
pub(crate) fn compile_with<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    parts: &[&[u8]],
    cached: Vec<u8>,
) -> Result<v8::Local<'s, v8::WasmModuleObject>, String> {
    type Answer = Result<v8::Global<v8::WasmModuleObject>, v8::Global<v8::Value>>;
    CACHED.with(|slot| *slot.borrow_mut() = cached);
    let mut compilation = v8::WasmModuleCompilation::new();
    compilation.set_has_compiled_module_bytes();
    for part in parts {
        compilation.on_bytes_received(part);
    }
    let done: std::rc::Rc<RefCell<Option<Answer>>> = std::rc::Rc::default();
    let answer = std::rc::Rc::clone(&done);
    compilation.finish(scope, Some(hand_cached), move |isolate, result| {
        *answer.borrow_mut() = Some(match result {
            Ok(module) => Ok(v8::Global::new(isolate, module)),
            Err(error) => Err(v8::Global::new(isolate, error)),
        });
    });
    let platform = crate::engine::platform();
    while done.borrow().is_none() {
        v8::Platform::pump_message_loop(&platform, scope, true);
    }
    CACHED.with(|slot| slot.borrow_mut().clear());
    let answer = done.borrow_mut().take();
    match answer {
        Some(Ok(module)) => Ok(v8::Local::new(scope, module)),
        Some(Err(error)) => Err(v8::Local::new(scope, error).to_rust_string_lossy(scope)),
        None => Err("V8 gave no answer".to_owned()),
    }
}

/// `v8::CompiledWasmModule::Serialize`, which rusty_v8 does not bind, called by its symbol in the
/// prebuilt library (third-party/v8). `OwnedBuffer` holds a `std::unique_ptr<const uint8_t[]>`,
/// which Chromium's libc++ makes trivial for calls, so under the Itanium ABI (Linux, macOS,
/// Android) the method takes `this` as its argument and returns the buffer and its size in
/// registers, as a function returning a two-word struct does. The buffer is freed with the
/// prebuilt's `operator delete[]`. Windows' ABI returns it through a pointer instead; it is not
/// checked there yet, so Windows keeps no cache.
#[repr(C)]
#[cfg(not(windows))]
struct OwnedBuffer {
    buffer: *mut u8,
    size: usize,
}

// unsafe(ffi)
#[cfg(not(windows))]
unsafe extern "C" {
    #[link_name = "_ZN2v818CompiledWasmModule9SerializeEv"]
    fn compiled_wasm_module_serialize(this: *mut std::ffi::c_void) -> OwnedBuffer;
    #[link_name = "_ZdaPv"]
    fn operator_delete_array(pointer: *mut u8);
}

#[cfg(not(windows))]
pub(crate) fn serialized(module: &v8::CompiledWasmModule) -> Option<Vec<u8>> {
    // A v8::CompiledWasmModule is the pointer to its C++ object (wasm.rs in the v8 crate).
    // unsafe(memory)
    let this = unsafe { *std::ptr::from_ref(module).cast::<*mut std::ffi::c_void>() };
    // The prebuilt's own method on its own object; see OwnedBuffer.
    // unsafe(ffi)
    let owned = unsafe { compiled_wasm_module_serialize(this) };
    if owned.buffer.is_null() {
        return None;
    }
    // V8 gave a buffer of `size` bytes, freed only below.
    // unsafe(ffi)
    let bytes = unsafe { std::slice::from_raw_parts(owned.buffer, owned.size) }.to_vec();
    // unsafe(ffi)
    unsafe { operator_delete_array(owned.buffer) };
    (!bytes.is_empty()).then_some(bytes)
}

#[cfg(windows)]
pub(crate) fn serialized(_: &v8::CompiledWasmModule) -> Option<Vec<u8>> {
    None
}
