//! V8, which every guest runs on: the process's one platform and its flags, a module as it is
//! compiled once and shared between isolates, what a module imports and exports (read from its
//! bytes, as V8 says only part of it), the memory cap of a pure guest, and the few JavaScript API
//! calls (`WebAssembly.Memory`, `Instance`, `Global`, a table's `grow` and `set`) the host makes
//! from Rust. No JavaScript is compiled: the host reaches the API through V8's object calls.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use be_wasm_guest_host::canonical::exports::program;
use wasmparser::{Chunk, ExternalKind, Parser, Payload, TypeRef, Validator, WasmFeatures};

/// V8 keeps this many frames of a trap's stack, which is the backtrace an app's failure shows.
const BACKTRACE_FRAMES: usize = 100;

pub(crate) const PAGE: u64 = 65536;

/// The most entries a table may hold: 8 MB of V8's heap. Rust's function tables hold the
/// functions whose addresses are taken, far fewer.
const TABLE_ENTRIES: u32 = 1 << 20;

static PLATFORM: OnceLock<v8::SharedRef<v8::Platform>> = OnceLock::new();
static FLAGS: OnceLock<String> = OnceLock::new();
static TRAP_HANDLER: OnceLock<bool> = OnceLock::new();

/// The platform V8 runs on, whose message loop a compilation that finishes later is pumped on.
pub(crate) fn platform() -> v8::SharedRef<v8::Platform> {
    initialize();
    PLATFORM
        .get()
        .cloned()
        .unwrap_or_else(|| unreachable!("V8 is initialized"))
}

/// A hash of the flags V8 runs with, and whether its trap handler is on, which code cached under
/// others is kept apart by: code compiled for guard regions does not check its own bounds.
pub(crate) fn flags_hash() -> String {
    initialize();
    let flags = format!(
        "{} trap-handler={}",
        FLAGS.get().map_or("", String::as_str),
        memories_stay_put()
    );
    be_wasm_dylink::identity(flags.as_bytes())[..16].to_owned()
}

/// Whether every wasm32 memory stays where it was made while it grows. With V8's trap handler on,
/// each is reserved in full with guard regions around it, and V8 grows it only in place (else
/// the grow fails), so its base never moves; the gpu and transport imports then read it without
/// V8, as fast-API calls (gpu.rs). Where the trap handler cannot be had, or the process has too
/// little address space for it (`ROOM`), a memory may move when it grows, and the imports are
/// ordinary calls that ask V8 where it is.
pub(crate) fn memories_stay_put() -> bool {
    initialize();
    TRAP_HANDLER.get().copied().unwrap_or(false)
}

/// Whether V8 names the guests' functions for `perf` (`initialize`).
fn perf_map() -> bool {
    std::env::var_os("BE3_PERF_MAP").is_some()
}

/// Starts V8 once for the process. `--wasm-unsafe-fast-api-wrapper` lets a wasm import call a
/// fast-API function directly, which is how every gpu and transport call reaches the host without
/// JavaScript in between (gpu.rs). With `BE3_PERF_MAP` set, V8 writes the perf map that names the
/// guests' compiled functions for `perf` (projects/be3/guides/performance.md). `BE3_V8_FLAGS` adds flags of
/// its own, which the tests use.
pub(crate) fn initialize() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        // The fast-API wrapper skips the checks V8 makes when a wasm import is an ordinary
        // function: that its arguments convert to what the function's signature names. Every
        // fast function here takes exactly the import's own wasm types (gpu.rs generates its
        // signature and its CFunctionInfo from one list), so there is nothing a guest's call
        // could convert wrongly; an import with another signature fails to link instead.
        //
        // A table holds at most TABLE_ENTRIES, so the one table a guest may have (Shape::bounded)
        // takes a bounded share of its isolate's heap.
        let mut flags = format!(
            "--wasm-unsafe-fast-api-wrapper --stack-trace-limit={BACKTRACE_FRAMES} \
             --wasm-max-table-size={TABLE_ENTRIES}"
        );
        if perf_map() {
            // The perf map goes to /tmp/perf-PID.map. --perf-basic-prof also turns on V8's log,
            // which would otherwise be an isolate-*.log in the working directory per isolate.
            flags.push_str(" --perf-basic-prof --no-logfile-per-isolate --logfile=/dev/null");
        }
        // Flags a test adds: the tests run on Liftoff alone (`--liftoff-only`), since in a
        // process that lives a few seconds TurboFan's background optimising was a fifth of a
        // host test's CPU and paid for nothing (projects/be3/guides/performance.md).
        if let Some(extra) = std::env::var_os("BE3_V8_FLAGS") {
            flags.push(' ');
            flags.push_str(&extra.to_string_lossy());
        }
        v8::V8::set_flags_from_string(&flags);
        let _ = FLAGS.set(flags);
        // V8's own signal handler, which passes on any fault that is not a guest's out-of-bounds
        // access to the handler it found (memories_stay_put).
        let _ = TRAP_HANDLER.set(has_room() && v8::V8::enable_web_assembly_trap_handler(true));
        // Its threads compile and collect garbage beside the frames, and take after the one that
        // starts them. No helper thread may do that for this one: where the processor has memory
        // protection keys, making the platform makes the key of V8's code memory, which only the
        // thread that made it and those started from it since can use. A guest on any other faults.
        let platform = be_wasm_thread_priority::starting_normal(|| {
            v8::new_default_platform(0, false).make_shared()
        });
        let _ = PLATFORM.set(platform.clone());
        v8::V8::initialize_platform(platform);
        v8::V8::initialize();
    });
}

/// The address space a process must have room to reserve before V8's trap handler is turned on.
/// With it, every wasm32 memory, each guest's and each worker's, takes about 10 GiB of address
/// space (its 4 GiB and guard regions), so this is room for some 400 of them. A 64-bit Linux on
/// x86_64 has 128 TiB; an arm64 Linux kernel built with 39-bit addresses, as vendor kernels such
/// as the PineNote's may be, has 512 GiB, which would run out after a few dozen guests, so there
/// the memories may move and the imports are ordinary calls. Tried once, as V8 starts.
#[cfg(unix)]
const ROOM: usize = 4 << 40;

/// Whether the process can reserve `ROOM` of address space, tried by reserving it and letting it go.
#[cfg(unix)]
fn has_room() -> bool {
    // a reservation of no pages anyone may touch, unmapped at once.
    // unsafe(ffi)
    unsafe {
        let reserved = libc::mmap(
            std::ptr::null_mut(),
            ROOM,
            libc::PROT_NONE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
            -1,
            0,
        );
        if reserved == libc::MAP_FAILED {
            return false;
        }
        libc::munmap(reserved, ROOM);
    }
    true
}

/// A 64-bit Windows process has 128 TiB of address space.
#[cfg(not(unix))]
fn has_room() -> bool {
    cfg!(target_pointer_width = "64")
}

/// The most a guest's isolate holds on V8's own heap (its table, exceptions and the host's few
/// objects; a guest's linear memory is apart from it), and how far past it the isolate may go
/// while it stops. Only a backstop: V8 does not always deliver the termination once a heap is
/// held at its limit (with its tiering, measured on 152.2.0), so Shape::bounded keeps every guest
/// far under it.
const HEAP_LIMIT: usize = 512 << 20;
const HEAP_GRACE: usize = 64 << 20;

pub(crate) const OUT_OF_MEMORY: &str = "the app ran out of memory";

/// Whether an isolate reached HEAP_LIMIT, which V8 would otherwise answer by ending the process.
pub(crate) struct Exhausted {
    reached: std::sync::atomic::AtomicBool,
    isolate: v8::IsolateHandle,
}

impl Exhausted {
    pub(crate) fn reached(&self) -> bool {
        self.reached.load(std::sync::atomic::Ordering::SeqCst)
    }
}

// unsafe(ffi)
/// Near HEAP_LIMIT: the guest is stopped, and its isolate given the grace to unwind.
unsafe extern "C" fn near_heap_limit(
    data: *mut std::ffi::c_void,
    current: usize,
    _initial: usize,
) -> usize {
    // data is the Exhausted the isolate's owner keeps until the isolate is gone.
    // unsafe(memory)
    let exhausted = unsafe { &*data.cast::<Exhausted>() };
    // The grace is given once: should a guest fill the heap all the same, V8 then ends the
    // process near the limit rather than letting one isolate take the machine.
    if exhausted
        .reached
        .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        return current;
    }
    exhausted.isolate.terminate_execution();
    current + HEAP_GRACE
}

/// A new isolate, which one thread at a time may lock, with the one context every guest call on
/// it runs in, and its heap's watch, which must outlive it. Each lock is followed by
/// `limit_stack`.
pub(crate) struct Isolate {
    pub(crate) shared: v8::SharedIsolate,
    pub(crate) context: v8::Global<v8::Context>,
    pub(crate) exhausted: Arc<Exhausted>,
}

pub(crate) fn isolate() -> Isolate {
    initialize();
    let params = v8::CreateParams::default().heap_limits(0, HEAP_LIMIT);
    // the isolate is new, so nothing holds a weak handle to it or a cppgc heap.
    // unsafe(ffi)
    let shared = unsafe { v8::Isolate::new(params).try_into_shared() }
        .unwrap_or_else(|_| panic!("a new isolate could not be shared"));
    let exhausted = Arc::new(Exhausted {
        reached: std::sync::atomic::AtomicBool::new(false),
        isolate: shared.thread_safe_handle(),
    });
    let context = {
        let mut locker = shared.lock();
        limit_stack(&locker);
        locker.add_near_heap_limit_callback(
            near_heap_limit,
            Arc::as_ptr(&exhausted).cast_mut().cast(),
        );
        v8::scope!(let scope, &mut *locker);
        let context = v8::Context::new(scope, Default::default());
        v8::Global::new(scope, context)
    };
    Isolate {
        shared,
        context,
        exhausted,
    }
}

/// The room kept at the end of a thread's stack below the deepest guest frame V8 lets run: for
/// what the guest's imports run in the host, and for V8 to throw its `RangeError`. A guest at
/// its limit may call an import that recurses deep in native code (naga reading a guest's
/// shader), and glibc reports a stack whose last 1 MiB is a guard gap under `ulimit -s
/// unlimited`, so it is 2 MiB, or a quarter of a smaller thread's stack (a 2 MiB thread's, as
/// Rust spawns them by default), which leaves its guests the rest.
const STACK_MARGIN: usize = 2 << 20;

/// The room kept on a thread whose stack is `size` bytes (`STACK_MARGIN`).
fn margin(size: usize) -> usize {
    STACK_MARGIN.min(size / 4)
}

/// Lets a guest on `isolate`, just locked on this thread, grow its stack to `STACK_MARGIN`
/// short of the end of this thread's real stack, however deep in it the guest is entered. V8
/// on its own allows a fixed size below where a thread first locked the isolate, which a guest
/// entered deeper than that (the root, from deep in be-host's frames) runs out of at once; with
/// a lock, V8 takes a limit only from `SetStackLimit` while it is held, on each thread.
pub(crate) fn limit_stack(isolate: &v8::Isolate) {
    let Some((end, size)) = STACK_END.with(|end| *end.get_or_init(stack_end)) else {
        return;
    };
    // the binding's raw isolate pointer is the C++ v8::Isolate*, a pointer wide; the
    // isolate is locked on this thread, as SetStackLimit asks, and the limit lies in this
    // thread's stack.
    // unsafe(ffi)
    unsafe {
        let raw: *mut std::ffi::c_void = std::mem::transmute(isolate.as_raw_isolate_ptr());
        set_stack_limit(raw, end + margin(size));
    }
}

thread_local! {
    /// This thread's stack end and size, read once: reading them can be slow (glibc reads the
    /// process's memory map for the main thread).
    static STACK_END: std::cell::OnceCell<Option<(usize, usize)>> = const { std::cell::OnceCell::new() };
}

// v8::Isolate::SetStackLimit(uintptr_t), which the v8 crate (152.2.0) does not bind, reached by
// its C++ name in rusty_v8's prebuilt library: each of third-party/v8's pinned libraries
// defines it under these names (Mach-O's leading underscore is added by the linker). A member
// function takes the isolate as its first argument on every platform built here. The proper
// fix is a C++ shim compiled against the crate's v8/include once the build has a C++
// toolchain for every platform, or the crate binding it; projects/be3/plans/deferred/backlog.md.
// unsafe(ffi)
unsafe extern "C" {
    #[cfg_attr(windows, link_name = "?SetStackLimit@Isolate@v8@@QEAAX_K@Z")]
    #[cfg_attr(not(windows), link_name = "_ZN2v87Isolate13SetStackLimitEm")]
    fn set_stack_limit(isolate: *mut std::ffi::c_void, limit: usize);
}

/// The lowest address of this thread's stack, which grows down toward it, and the stack's size,
/// as the platform reports them: none where it cannot say, which leaves V8's own limit.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn stack_end() -> Option<(usize, usize)> {
    let mut attributes = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    // pthread_getattr_np fills the attributes it is handed, which are destroyed once read.
    // unsafe(ffi)
    unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), attributes.as_mut_ptr()) != 0 {
            return None;
        }
        let mut address = std::ptr::null_mut();
        let mut size = 0;
        let read = libc::pthread_attr_getstack(attributes.as_ptr(), &mut address, &mut size);
        libc::pthread_attr_destroy(attributes.as_mut_ptr());
        (read == 0 && !address.is_null()).then_some((address as usize, size))
    }
}

#[cfg(target_vendor = "apple")]
fn stack_end() -> Option<(usize, usize)> {
    // both read the calling thread's own stack.
    // unsafe(ffi)
    unsafe {
        let thread = libc::pthread_self();
        let top = libc::pthread_get_stackaddr_np(thread) as usize;
        let size = libc::pthread_get_stacksize_np(thread);
        Some((top.checked_sub(size)?, size))
    }
}

#[cfg(windows)]
fn stack_end() -> Option<(usize, usize)> {
    // unsafe(ffi)
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
    }
    let (mut low, mut high) = (0, 0);
    // it writes the calling thread's stack bounds into the two it is handed.
    // unsafe(ffi)
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    (low != 0 && high > low).then_some((low, high - low))
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    windows
)))]
fn stack_end() -> Option<(usize, usize)> {
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Function,
    Table,
    Memory(Memory),
    Global,
    Tag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Memory {
    pub(crate) initial: u64,
    pub(crate) maximum: Option<u64>,
    pub(crate) shared: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Import {
    pub(crate) module: String,
    pub(crate) name: String,
    pub(crate) kind: Kind,
}

/// What a module imports, in its order, and what it is made of.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shape {
    pub(crate) imports: Vec<Import>,
    /// The tables it defines.
    pub(crate) tables: usize,
    /// Whether it declares garbage-collected types (structs, arrays).
    pub(crate) collected: bool,
    /// The functions it defines.
    pub(crate) functions: usize,
    /// Whether a memory it imports or defines is shared.
    pub(crate) shared: bool,
    /// How it is linked to its libraries, if it is to any.
    pub(crate) plan: Option<Arc<be_wasm_dylink::Plan>>,
}

/// Why V8 would not take a module either.
fn invalid(error: wasmparser::BinaryReaderError) -> String {
    format!("the module is not valid: {error}")
}

/// Each section of a module with where it lies, its header included: the code's as a whole, which
/// is most of a module, walked by nobody but V8.
pub(crate) fn sections(
    bytes: &[u8],
) -> impl Iterator<Item = Result<(Range<usize>, Payload<'_>), String>> {
    let mut parser = Parser::new(0);
    let mut at = Some(0);
    std::iter::from_fn(move || {
        let start = at.take()?;
        let parsed = match bytes.get(start..) {
            Some(rest) => parser.parse(rest, true).map_err(invalid),
            None => Err("the module ends within its code".to_owned()),
        };
        let (consumed, payload) = match parsed {
            Ok(Chunk::Parsed {
                payload: Payload::End(_),
                ..
            }) => return None,
            Ok(Chunk::Parsed { consumed, payload }) => (consumed, payload),
            Ok(Chunk::NeedMoreData(_)) => return Some(Err("the module is cut short".to_owned())),
            Err(error) => return Some(Err(error)),
        };
        let mut end = start + consumed;
        if let Payload::CodeSectionStart { size, .. } = payload {
            parser.skip_section();
            end += size as usize;
        }
        at = Some(end);
        Some(Ok((start..end, payload)))
    })
}

/// `section` as it lies in a module.
fn encoded(section: &impl wasm_encoder::Section) -> Vec<u8> {
    let mut bytes = vec![section.id()];
    section.encode(&mut bytes);
    bytes
}

/// A module to compile: the bytes it was read as, of which one stretch may be replaced. V8 is
/// handed the parts, so the tens of megabytes of a library with other exports are neither copied
/// nor walked for them.
pub(crate) struct Source<'a> {
    bytes: Cow<'a, [u8]>,
    replaced: Option<(Range<usize>, Vec<u8>)>,
    pub(crate) shape: Arc<Shape>,
    /// What says which library it is, and what its exports were made for (`cache::entry`).
    library: String,
}

impl<'a> Source<'a> {
    pub(crate) fn whole(bytes: impl Into<Cow<'a, [u8]>>) -> Result<Self, String> {
        let bytes = bytes.into();
        Ok(Self {
            shape: Arc::new(Shape::read(&bytes)?),
            bytes,
            replaced: None,
            library: String::new(),
        })
    }

    /// The library `named` says it is, of `shape` and checked to be it, with only the exports
    /// `kept` names (`trimmed`).
    pub(crate) fn library(
        bytes: Vec<u8>,
        shape: Arc<Shape>,
        named: String,
        kept: impl Fn(&str) -> bool,
    ) -> Result<Self, String> {
        Ok(Self {
            replaced: trimmed(&bytes, kept)?,
            bytes: bytes.into(),
            shape,
            library: named,
        })
    }

    pub(crate) fn parts(&self) -> [&[u8]; 3] {
        match &self.replaced {
            Some((range, new)) => [&self.bytes[..range.start], new, &self.bytes[range.end..]],
            None => [&self.bytes, &[], &[]],
        }
    }

    /// Where the code cache keeps what V8 makes of it: found by what is not known of it already,
    /// all of it or what a library's exports became.
    fn entry(&self) -> Option<std::path::PathBuf> {
        let new = self.replaced.as_ref().map(|(_, new)| new.as_slice());
        crate::cache::entry(new.unwrap_or(&self.bytes), &self.library)
    }

    pub(crate) fn is(&self, mut bytes: &[u8]) -> bool {
        self.parts().into_iter().all(|part| {
            let same = bytes.strip_prefix(part);
            bytes = same.unwrap_or_default();
            same.is_some()
        }) && bytes.is_empty()
    }
}

impl Shape {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut shape = Self::default();
        for section in sections(bytes) {
            match section?.1 {
                Payload::TypeSection(reader) => {
                    for group in reader {
                        shape.collected |= group.map_err(invalid)?.into_types().any(|kind| {
                            !matches!(
                                kind.composite_type.inner,
                                wasmparser::CompositeInnerType::Func(_)
                            )
                        });
                    }
                }
                Payload::TableSection(reader) => shape.tables += reader.count() as usize,
                Payload::FunctionSection(reader) => shape.functions = reader.count() as usize,
                Payload::ImportSection(reader) => {
                    for import in reader.into_imports() {
                        let import = import.map_err(invalid)?;
                        let kind = match import.ty {
                            TypeRef::Func(_) | TypeRef::FuncExact(_) => Kind::Function,
                            TypeRef::Table(_) => Kind::Table,
                            TypeRef::Memory(memory) => {
                                if memory.memory64 {
                                    return Err("the module imports a 64-bit memory".to_owned());
                                }
                                shape.shared |= memory.shared;
                                Kind::Memory(Memory {
                                    initial: memory.initial,
                                    maximum: memory.maximum,
                                    shared: memory.shared,
                                })
                            }
                            TypeRef::Global(_) => Kind::Global,
                            TypeRef::Tag(_) => Kind::Tag,
                        };
                        shape.imports.push(Import {
                            module: import.module.to_owned(),
                            name: import.name.to_owned(),
                            kind,
                        });
                    }
                }
                Payload::MemorySection(reader) => {
                    for memory in reader {
                        shape.shared |= memory.map_err(invalid)?.shared;
                    }
                }
                Payload::CustomSection(section)
                    if section.name() == be_wasm_dylink::PLAN_SECTION =>
                {
                    shape.plan = Some(Arc::new(be_wasm_dylink::Plan::read(section.data())?));
                }
                _ => {}
            }
        }
        Ok(shape)
    }

    /// Refuses what would let a guest fill V8's own heap, which V8 cannot stop it doing once the
    /// heap is at its limit (it no longer delivers a termination): garbage-collected objects,
    /// and tables past one (whose size `--wasm-max-table-size` bounds).
    pub(crate) fn bounded(&self) -> Result<(), String> {
        if self.collected {
            return Err(
                "the module declares garbage-collected types, which no guest may".to_owned(),
            );
        }
        let imported = self
            .imports
            .iter()
            .filter(|import| import.kind == Kind::Table)
            .count();
        if self.tables + imported > 1 {
            return Err("the module has more than one table, which no guest may".to_owned());
        }
        Ok(())
    }

    pub(crate) fn memory_import(&self) -> Option<&Import> {
        self.imports
            .iter()
            .find(|import| matches!(import.kind, Kind::Memory(_)))
    }
}

/// The module a guest starts with, compiled already or yet to be.
pub(crate) enum Loading<'a> {
    Read(Source<'a>),
    Compiled(Module),
}

impl Loading<'_> {
    pub(crate) fn shape(&self) -> &Arc<Shape> {
        match self {
            Self::Read(source) => &source.shape,
            Self::Compiled(module) => &module.shape,
        }
    }

    pub(crate) fn compiled(self, scope: &mut v8::PinScope<'_, '_>) -> Result<Module, String> {
        match self {
            Self::Read(source) => compile(scope, &source),
            Self::Compiled(module) => Ok(module),
        }
    }
}

/// Runs `compile` on an isolate of its own, for what no guest's thread compiles.
pub(crate) fn apart<T>(compile: impl FnOnce(&mut v8::PinScope<'_, '_>) -> T) -> T {
    let Isolate {
        shared: isolate,
        context,
        exhausted,
    } = isolate();
    let made = {
        let mut locker = isolate.lock();
        limit_stack(&locker);
        v8::scope!(let scope, &mut *locker);
        let local = v8::Local::new(scope, &context);
        let scope = &mut v8::ContextScope::new(scope, local);
        compile(scope)
    };
    drop(context);
    drop(isolate);
    drop(exhausted);
    made
}

/// A module compiled once, which any isolate instantiates without compiling it again.
pub(crate) struct Compiled {
    pub(crate) module: v8::CompiledWasmModule,
    pub(crate) shape: Arc<Shape>,
}

pub(crate) type Module = Arc<Compiled>;

/// Compiles `source`, through the code cache if there is one.
pub(crate) fn compile(
    scope: &mut v8::PinScope<'_, '_>,
    source: &Source<'_>,
) -> Result<Module, String> {
    let Some(kept) = KEPT.get() else {
        let entry = source.entry();
        return compile_with_cache(scope, source, entry);
    };
    let lock = || kept.lock().unwrap_or_else(|held| held.into_inner());
    // Each kept module's bytes are V8's own (its wire bytes), held for it anyway.
    let found = |kept: &[Module]| {
        kept.iter()
            .find(|module| source.is(module.module.get_wire_bytes_ref()))
            .map(Arc::clone)
    };
    if let Some(module) = found(&lock()) {
        return Ok(module);
    }
    // Compiled apart from the lock, so apps starting together compile together; two compiles of
    // the same bytes at once keep the first. What is kept needs no code cache.
    let module = compile_with_cache(scope, source, None)?;
    let mut kept = lock();
    if let Some(module) = found(&kept) {
        return Ok(module);
    }
    kept.push(Arc::clone(&module));
    Ok(module)
}

/// Every module `compile` compiled once [`keep_compiled`] is called, found again by its bytes,
/// which V8 holds for it (its wire bytes): a process keeps few, and comparing bytes is cheaper
/// than hashing them.
static KEPT: OnceLock<std::sync::Mutex<Vec<Module>>> = OnceLock::new();

/// Keeps every module compiled from here on for the life of the process, with the code V8
/// compiled for it as it ran, and hands it to each later compile of the same bytes: for a
/// process that starts the same apps again and again, as be-host running the host tests'
/// sessions does (projects/be3/crates/be-host/src/sessions.rs) and a host test's process running hosts in
/// process (be-host's `testing`), in place of the code cache. Otherwise an
/// app's module goes once nothing runs it, and its next start compiles it again.
pub fn keep_compiled() {
    let _ = KEPT.set(std::sync::Mutex::default());
    let _ = KEPT_PURE.set(std::sync::Mutex::default());
}

/// Compiles `source` past the code cache: nothing is read from it or written to it, and the module
/// is held only by whoever holds it (the sandbox's modules from bytes).
pub(crate) fn compile_uncached(
    scope: &mut v8::PinScope<'_, '_>,
    source: &Source<'_>,
) -> Result<Module, String> {
    compile_with_cache(scope, source, None)
}

fn joined<'a>(parts: &[&'a [u8]; 3]) -> Cow<'a, [u8]> {
    match parts {
        [whole, [], []] => Cow::Borrowed(whole),
        parts => Cow::Owned(parts.concat()),
    }
}

fn compile_with_cache(
    scope: &mut v8::PinScope<'_, '_>,
    source: &Source<'_>,
    entry: Option<std::path::PathBuf>,
) -> Result<Module, String> {
    source.shape.bounded()?;
    let _compiling = entry.as_deref().and_then(crate::cache::compiling);
    if let Some(module) = entry.as_deref().and_then(crate::cache::compiled) {
        return Ok(module);
    }
    let unpacked;
    let parts = match perf_map() {
        true => {
            unpacked = be_wasm_dylink::names::unpacked(&source.parts().concat())?;
            [unpacked.as_slice(), &[], &[]]
        }
        false => source.parts(),
    };
    let cached = entry.as_deref().and_then(crate::cache::read);
    let offered = cached.as_ref().map_or(0, Vec::len);
    v8::tc_scope!(let caught, scope);
    let module = match cached {
        Some(cached) => crate::cache::compile_with(caught, &parts, cached),
        None => match v8::WasmModuleObject::compile(caught, &joined(&parts)) {
            Some(module) => Ok(module),
            None => Err(thrown!(caught)),
        },
    };
    let module =
        module.map_err(|error| format!("the app module could not be compiled: {error}"))?;
    let compiled = Arc::new(Compiled {
        module: module.get_compiled_module(),
        shape: Arc::clone(&source.shape),
    });
    if let Some(path) = entry {
        // What V8 took holds optimised code; an entry it refused (another CPU's) holds none of
        // this module's, and a later write replaces it whatever its size.
        let took = offered > 0 && crate::cache::serialized(&compiled.module).is_some();
        crate::cache::remember(&compiled, path, if took { offered } else { 0 });
    }
    Ok(compiled)
}

/// `stack`, what a guest of `modules` threw as V8 writes it, with the functions named whose names
/// a release build keeps compressed (be-wasm-dylink's `names`).
pub(crate) fn named(stack: &str, modules: &[Module]) -> String {
    be_wasm_dylink::names::named(stack, |url| {
        let held = |module: &&Module| module.module.source_url() == url;
        Some(modules.iter().find(held)?.module.get_wire_bytes_ref())
    })
}

/// A pure guest's module, checked for what a pure guest may not use (threads and shared memory,
/// and relaxed SIMD, whose results differ between machines), with the memory it defines capped
/// at `limit` bytes: its maximum lowered to the cap, so the guest's growing past it fails as
/// growing past any maximum does.
pub(crate) fn pure(bytes: &[u8], limit: Option<usize>) -> Result<Vec<u8>, String> {
    let Some(kept) = KEPT_PURE.get() else {
        return pure_now(bytes, limit);
    };
    let lock = || kept.lock().unwrap_or_else(|held| held.into_inner());
    if let Some((_, _, checked)) = lock()
        .iter()
        .find(|(held, at, _)| *at == limit && held.as_slice() == bytes)
    {
        return Ok(checked.clone());
    }
    let checked = pure_now(bytes, limit)?;
    lock().push((bytes.to_vec(), limit, checked.clone()));
    Ok(checked)
}

/// Each pure guest's module `pure` checked, with its cap and what it answered, once
/// [`keep_compiled`] is called, so a module started again is not checked again.
static KEPT_PURE: OnceLock<std::sync::Mutex<Vec<(Vec<u8>, Option<usize>, Vec<u8>)>>> =
    OnceLock::new();

fn pure_now(bytes: &[u8], limit: Option<usize>) -> Result<Vec<u8>, String> {
    check_pure(bytes)?;
    match limit {
        Some(limit) => capped(bytes, pages(limit)),
        None => Ok(bytes.to_vec()),
    }
}

/// Checks a module for what a pure guest may not use (`pure`).
pub(crate) fn check_pure(bytes: &[u8]) -> Result<(), String> {
    // No garbage-collected objects or strings either, which live on V8's heap where the memory cap
    // does not reach, and one 32-bit memory, so the cap is the guest's whole memory.
    let features = WasmFeatures::default()
        - WasmFeatures::THREADS
        - WasmFeatures::SHARED_EVERYTHING_THREADS
        - WasmFeatures::RELAXED_SIMD
        - WasmFeatures::GC
        - WasmFeatures::MULTI_MEMORY
        - WasmFeatures::MEMORY64;
    Validator::new_with_features(features)
        .validate_all(bytes)
        .map_err(|error| format!("the guest uses what a pure guest may not: {error}"))?;
    Ok(())
}

pub(crate) fn pages(limit: usize) -> u64 {
    limit as u64 / PAGE
}

/// The maximum a memory may grow to under a cap of `cap` pages.
pub(crate) fn capped_maximum(memory: &Memory, cap: u64) -> Result<u64, String> {
    if memory.initial > cap {
        return Err(format!(
            "the guest's memory starts at {} pages, past its limit of {cap}",
            memory.initial
        ));
    }
    Ok(memory.maximum.map_or(cap, |maximum| maximum.min(cap)))
}

/// `bytes` with the memory the module defines, if any, held to `limit` bytes. One it imports is
/// held to it as it is made (`capped_maximum`).
pub(crate) fn limited(bytes: Vec<u8>, limit: usize) -> Result<Vec<u8>, String> {
    for section in sections(&bytes) {
        match section?.1 {
            Payload::MemorySection(_) => return capped(&bytes, pages(limit)),
            // The memories come before the exports, and those before the code.
            Payload::ExportSection(_) | Payload::CodeSectionStart { .. } => break,
            _ => {}
        }
    }
    Ok(bytes)
}

fn capped(bytes: &[u8], cap: u64) -> Result<Vec<u8>, String> {
    for section in sections(bytes) {
        let (range, Payload::MemorySection(reader)) = section? else {
            continue;
        };
        let mut memories = wasm_encoder::MemorySection::new();
        for memory in reader {
            let memory = memory.map_err(invalid)?;
            let maximum = capped_maximum(
                &Memory {
                    initial: memory.initial,
                    maximum: memory.maximum,
                    shared: memory.shared,
                },
                cap,
            )?;
            memories.memory(wasm_encoder::MemoryType {
                minimum: memory.initial,
                maximum: Some(maximum),
                memory64: memory.memory64,
                shared: memory.shared,
                page_size_log2: memory.page_size_log2,
            });
        }
        return Ok([
            &bytes[..range.start],
            &encoded(&memories),
            &bytes[range.end..],
        ]
        .concat());
    }
    Ok(bytes.to_vec())
}

/// The host functions and values an isolate offers its guests, by module and name.
#[derive(Default)]
pub(crate) struct Defined<'s>(HashMap<(String, String), v8::Local<'s, v8::Value>>);

impl<'s> Defined<'s> {
    pub(crate) fn define(&mut self, module: &str, name: &str, value: v8::Local<'s, v8::Value>) {
        self.0.insert((module.to_owned(), name.to_owned()), value);
    }

    pub(crate) fn get(&self, module: &str, name: &str) -> Option<v8::Local<'s, v8::Value>> {
        self.0.get(&(module.to_owned(), name.to_owned())).copied()
    }
}

/// Makes `defined[module][name]` an ordinary host function with `data` (its State).
pub(crate) fn function<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    defined: &mut Defined<'s>,
    module: &str,
    name: &str,
    data: v8::Local<'s, v8::Value>,
    callback: impl v8::MapFnTo<v8::FunctionCallback>,
) -> Result<(), String> {
    let function = v8::Function::builder(callback)
        .data(data)
        .build(scope)
        .ok_or_else(|| format!("{module}.{name} could not be made"))?;
    defined.define(module, name, function.into());
    Ok(())
}

/// The canonical ABI's export that finds room in the guest for a result's lists.
pub(crate) const REALLOC: &str = "cabi_realloc";

/// The exports the host itself calls, which no module imports.
const HOST_ENTRIES: [&str; 7] = [
    REALLOC,
    "_initialize",
    "_start",
    "wasi_thread_start",
    program::START,
    program::STEP,
    program::SHUTDOWN,
];

/// Where a library's exports lie, and those that take their place: only the functions and globals
/// `kept` names, and every export the loader reads itself (`__`-prefixed). A library exports every
/// symbol, since it cannot know what an app will use, and instantiating makes a function object and
/// a property for each: in beui's, a hundred thousand of them, which was most of what instantiating
/// an app cost.
fn trimmed(
    bytes: &[u8],
    kept: impl Fn(&str) -> bool,
) -> Result<Option<(Range<usize>, Vec<u8>)>, String> {
    for section in sections(bytes) {
        let (range, Payload::ExportSection(reader)) = section? else {
            continue;
        };
        let mut exports = wasm_encoder::ExportSection::new();
        for export in reader {
            let export = export.map_err(invalid)?;
            let kind = match export.kind {
                ExternalKind::Func | ExternalKind::FuncExact => wasm_encoder::ExportKind::Func,
                ExternalKind::Table => wasm_encoder::ExportKind::Table,
                ExternalKind::Memory => wasm_encoder::ExportKind::Memory,
                ExternalKind::Global => wasm_encoder::ExportKind::Global,
                ExternalKind::Tag => wasm_encoder::ExportKind::Tag,
            };
            let named = matches!(
                kind,
                wasm_encoder::ExportKind::Func | wasm_encoder::ExportKind::Global
            );
            if !named
                || export.name.starts_with("__")
                || HOST_ENTRIES.contains(&export.name)
                || kept(export.name)
            {
                exports.export(export.name, kind, export.index);
            }
        }
        return Ok(Some((range, encoded(&exports))));
    }
    Ok(None)
}

pub(crate) fn key<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str) -> v8::Local<'s, v8::Value> {
    v8::String::new(scope, name)
        .unwrap_or_else(|| v8::String::empty(scope))
        .into()
}

pub(crate) fn get<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Value>> {
    let name = key(scope, name);
    object
        .get(scope, name)
        .filter(|value| !value.is_undefined())
}

pub(crate) fn set(
    scope: &mut v8::PinScope<'_, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    value: v8::Local<v8::Value>,
) {
    let name = key(scope, name);
    object.set(scope, name, value);
}

/// `WebAssembly[name]`.
pub(crate) fn web_assembly<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
) -> Result<v8::Local<'s, v8::Function>, String> {
    let global = scope.get_current_context().global(scope);
    get(scope, global, "WebAssembly")
        .and_then(|wasm| wasm.to_object(scope))
        .and_then(|wasm| get(scope, wasm, name))
        .and_then(|constructor| constructor.try_into().ok())
        .ok_or_else(|| format!("V8 has no WebAssembly.{name}"))
}

/// Calls `object[name](...arguments)`.
pub(crate) fn call<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
    arguments: &[v8::Local<v8::Value>],
) -> Option<v8::Local<'s, v8::Value>> {
    let method: v8::Local<v8::Function> = get(scope, object, name)?.try_into().ok()?;
    method.call(scope, object.into(), arguments)
}

pub(crate) fn number<'s>(scope: &mut v8::PinScope<'s, '_>, value: f64) -> v8::Local<'s, v8::Value> {
    v8::Number::new(scope, value).into()
}

/// A new `WebAssembly.Memory`.
pub(crate) fn memory<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    initial: u64,
    maximum: Option<u64>,
) -> Result<v8::Local<'s, v8::Object>, String> {
    let descriptor = v8::Object::new(scope);
    let initial = number(scope, initial as f64);
    set(scope, descriptor, "initial", initial);
    if let Some(maximum) = maximum {
        let maximum = number(scope, maximum as f64);
        set(scope, descriptor, "maximum", maximum);
    }
    let constructor = web_assembly(scope, "Memory")?;
    constructor
        .new_instance(scope, &[descriptor.into()])
        .ok_or_else(|| "the app memory could not be created".to_owned())
}

/// A new `WebAssembly.Global` holding an i32.
pub(crate) fn global<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    value: i32,
    mutable: bool,
) -> Result<v8::Local<'s, v8::Value>, String> {
    let descriptor = v8::Object::new(scope);
    let i32 = key(scope, "i32");
    set(scope, descriptor, "value", i32);
    let mutable = v8::Boolean::new(scope, mutable).into();
    set(scope, descriptor, "mutable", mutable);
    let constructor = web_assembly(scope, "Global")?;
    let value = v8::Integer::new(scope, value).into();
    constructor
        .new_instance(scope, &[descriptor.into(), value])
        .map(Into::into)
        .ok_or_else(|| "an app global could not be made".to_owned())
}

/// The i32 a `WebAssembly.Global` holds.
pub(crate) fn global_value(
    scope: &mut v8::PinScope<'_, '_>,
    global: v8::Local<v8::Value>,
) -> Option<i32> {
    let global = global.to_object(scope)?;
    get(scope, global, "value")?.int32_value(scope)
}

pub(crate) fn set_global_value(
    scope: &mut v8::PinScope<'_, '_>,
    global: v8::Local<v8::Value>,
    value: i32,
) -> Option<()> {
    let global = global.to_object(scope)?;
    let value = v8::Integer::new(scope, value).into();
    let name = key(scope, "value");
    global.set(scope, name, value).map(|_| ())
}

/// What a `TryCatch` caught, with its stack where it has one, which for a trap is the guest's
/// backtrace.
macro_rules! thrown {
    ($caught:expr) => {{
        let caught = &mut *$caught;
        match caught.exception() {
            None => "nothing was thrown".to_owned(),
            Some(exception) => {
                let stack = exception
                    .to_object(caught)
                    .and_then(|object| $crate::engine::get(caught, object, "stack"))
                    .filter(|stack| stack.is_string());
                match stack {
                    Some(stack) => stack.to_rust_string_lossy(caught),
                    None => exception.to_rust_string_lossy(caught),
                }
            }
        }
    }};
}

pub(crate) use thrown;
