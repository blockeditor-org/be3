# App libraries

An app is either **standalone**, one plain wasm module with everything in it
(written against the raw app interface below, in any language), or
**linked**: a position-independent module naming the libraries it needs,
which the host links it to at load time, natively on V8 and in the browser,
from the same files. A library holds what apps share (std, beui, wgpu, beui's
fonts, ...), so a linked app's module holds only its own code and the
generics instantiated for its types, and every app shares one file and one
compiled module per library.

## The libraries

A Rust app links two libraries, or one (`projects/be3/buck/wasm/defs.bzl`):

- **base**, `projects/be3/crates/be-sdk-library-base`, the root: std, wasi-libc, libc++,
  setjmp, wgpu with its custom backend, be-wasm-ops, be-sdk-api, be-sdk,
  be-wasm-schema, serde, uuid and what they need. Nothing in it depends on beui;
  be-sdk's state announces changes through callbacks any UI framework adapts
  (projects/be3/guides/blocks/apps.md, State and change callbacks).
- **beui**, `projects/be3/crates/be-sdk-library-beui`, above base: beui-reactive, beui,
  be-sdk-beui and be-sdk-beui-platform (renderer, fonts), with the bundled
  faces and the Rust crates that shape and draw them (skrifa, harfrust, zeno),
  and Vello's GPU renderer (`vello_gpu` over wgpu, and `vello_common`, with
  peniko, color, fearless_simd and guillotiere under them), which an app may
  also draw with directly.

A library crate's features belong to the library: change them only in its
`Cargo.toml`. buckify unifies features per platform, so an app that turns one
on (vello_gpu's `text`, say) silently rebuilds the shared library with it,
under a new identity and bigger, for every app. Every guest is in one feature
plan (`wasi-guest`), type modules too: a feature any of them turns on adds its
code, C included, to each guest that links the crate.

Every editor links both (`DEFAULT_LIBRARIES`) unless its `app()` says
otherwise, and its tests link a third (Tests, below); triangle names base
alone (`BASE_LIBRARY`), and
`app(libraries = [])` links an editor standalone. A library is linked whole
and exports everything, since it cannot know what a future app will use, so a
crate only one or two apps use stays in those apps. To move a crate into a
library, add it to the library crate's `Cargo.toml` and `lib.rs` and run
`./scripts/buckify`.

C code: libc++ and setjmp live in base even though base does not use them, so
every C++ library above shares one copy. wasi-libc functions some C library
calls are forced into base (`MATH` and `LIBC` in
`projects/be3/crates/be-wasm-link/src/lib.rs`); a module that calls a C function no library
has fails to link naming it, and adding it there fixes that. Any C a linked
module links must be compiled position-independent, which the apps' toolchain
does (`_wasi_flags` in `projects/monorepo/buck/toolchains/BUCK` adds `-fPIC`, which cc-rs
leaves out on wasm), so C libraries are built from source on it (as
`third-party/pdfium` builds PDFium); an archive built elsewhere will not link.

## Tests

An app's tests (`app_tests` in `projects/be3/buck/wasm/defs.bzl`: every `app()`'s, and
be-sdk's, be-sdk-beui's, beui-demo's and paint-review's) are one module linked
against the same libraries as the app, so they run against the libraries apps
ship with. Where those hold base and beui they also link **test**,
`projects/be3/crates/be-sdk-library-test`, above beui: be-sdk-test and what only it uses
(be-sdk-type-host, beui-host, the block store) and libtest, none of which an
app ships. A test module then holds only its crate, its tests and the
generics they instantiate: checklist's is 3.3 MB, against 47 MB with
everything in it. `app_tests(libraries = [])` links a standalone test module.

- **libtest.** The toolchain's prebuilt libtest, like std, is not
  position-independent, so it cannot be linked into a `-shared` module.
  `third-party/libtest` compiles libtest and getopts from the toolchain's
  rust-src; every test module names it as its `test` crate, which `rustc
  --test` then links in place of the toolchain's, and the test library links
  both archives whole, so test modules leave them out. Upgrading Rust means
  updating its pins.
- **Link.** rustc `--test` makes a WASI command; the linker drops
  `crt1-command.o` from a linked one, and rustc already exports
  `__main_void`, the test harness's `main`.
- **Run.** The harness (`wasm_test_harness`) passes app-test-runner each
  library in the closure, in order, as `--library`, and the module last.
  `Host::run_tests` links them as it links an app (`src/dylink.rs`), then
  calls `__main_void`, whose result is the exit code; a panic still ends the
  instance, and the rerun one at a time is unchanged.
- **Compile.** V8 compiles each library once in the runner's process and the
  test module as it loads; nothing is compiled ahead of the run.

A standalone module that links two C libraries with the same symbols gets
one definition of each name from whichever archive comes first; linked tests
run on the libraries the app ships instead.

## Identity

Rust has no stable ABI, so a module works only with the exact libraries it was
linked against. A library's identity is the SHA-256 of its module. A linked
module names its whole closure, in dependency order, as exported globals
`__be3_lib_<position>_<identity>`. Libraries are staged as
`lib-<identity>.wasm`; both hosts hash it before use and refuse one whose
hash is not its name. With a code cache a native host does so once on a device and then
knows the library by a faster checksum it kept (be-wasm-host's `cache::check_library`).

Every linked module carries a `be3.lib` custom section listing its name, the
libraries it needs, and the Rust archives and C libraries it holds; the
linker reads it.

## How the links are made

Every wasm link goes through `projects/be3/crates/be-wasm-link` (the toolchain's linker),
which otherwise passes it to rust-lld unchanged. The root is linked with
everything exported and at fixed addresses; a library above it
position-independent (`-shared`) with everything exported; a linked app
position-independent with only its own code. `libraries` on a rule names the
whole closure, not only direct uses.

A module above the root is linked `-Bsymbolic`, so what it defines binds to
its own definition: otherwise it reaches each of its symbols another module
could define through a `GOT.func` or `GOT.mem` import, which the loader answers
from the lowest module exporting the name, and a module carrying its own copy
of a C library another module also carries would be handed the other's.

A link that needs libraries reads their `be3.lib` sections and refuses a
closure that is incomplete or in which two libraries hold the same crate or C
library (two copies of beui-reactive would be two reactive runtimes, which
fails silently), leaves the closure's archives out so their symbols become
imports, checks every import resolves to exactly one library, and shortens
mangled symbol names to a hash (`be_wasm_dylink::short_symbol`; the `name`
section keeps readable names for backtraces, compressed in a release build as
`be_wasm_dylink::names` says).

rust-lld writes a module's relocations as code, `__wasm_apply_data_relocs`, with four
instructions or more for every pointer in its data: 2 MB in beui, run once for each
instance, which V8 took for hot and optimised for seconds of each start. be-wasm-link lists
those words in a passive data segment that a small loop reads (its `relocations.rs`),
and refuses a module whose relocations are written another way. The words that hold where
another module's symbol is, which only a `GOT` global says, stay stores: about a hundred in beui, 2 KB of code.

### The root

The root is the module holding std and wasi-libc. Rust's prebuilt std and
wasi-libc are compiled with absolute addresses, which rust-lld refuses in a
`-shared` link, so the root is linked at fixed addresses and owns its data,
stack, heap and table; it imports the memory the loader makes, and the loader
places everything else above it
(projects/be3/decisions/app_library_base_is_a_fixed_address_root.md). Every guest is
single-threaded `wasm32-wasip1` (projects/be3/decisions/guests_are_single_threaded.md), so
that memory is not shared, and LLVM lowers a thread-local to plain data: no
module has a thread-local block or imports another's thread-locals.

## Loading

`projects/be3/crates/be-wasm-dylink` plans the link as plain data (`Plan`): the libraries, where
each module's data goes, its table slots and what answers each import. The build makes the plan
once a module is linked and optimized (`package-tools plan`, in projects/be3/buck/wasm/defs.bzl's
module and test harness rules) and appends it to the module as the custom section `be3.plan`, so no
start reads the hundred thousand names a library exports; the module's data is placed relative to
where the memory grows. A module without the section is a standalone one. `projects/be3/crates/be-wasm-host/src/dylink.rs` (natively, on V8 through the JavaScript
WebAssembly API called from Rust) and `projects/be3/crates/be-host/web/dylink.js` (the
browser) only carry it out the same way: instantiate the root against the memory and run
`_initialize`, grow the memory for the other modules' data, then instantiate
and relocate each module in order and run its constructors before anything
above it is instantiated, once, on the guest's one thread. The browser
instantiates each asynchronously, as a page's main thread must a module past
8MB: the root be-host runs in place of its UI is linked on the page itself. Everything is
linked at start and nothing loads later; with no threads to share a table
with, a library could, but nothing asks for it yet.

Natively each library is compiled once per process and shared between the
isolates of every app as a `v8::CompiledWasmModule` (`Host` in be-wasm-host),
so later apps compile only themselves. In a browser the first worker to need a
library fetches, hashes and compiles it, and hands the `WebAssembly.Module` to
the page or worker that spawned it, which starts every later guest with the
libraries it holds (`be3Libraries` in be-host's `web/dylink.js` and
be-wasm-guest-host's `web.rs`). Each compile is a
`WebAssembly.compileStreaming`, which lets the browser cache it; the server
must serve `.wasm` as `application/wasm` for that. Every module, the pages'
own too, is fetched by be-wasm-guest-host's `fetch_module.js`, which fails one
that nothing more comes of for a while, so what waits for it can say so.

## The raw app interface

An app needs no Rust and no library: a standalone app is one plain wasm module
with no `dylink.0` section and no `__be3_lib_*` export, which the host
instantiates as it is. `projects/be3/crates/be-wasm-host/src/tests/standalone.wat` is one
that paints through the gpu.

Every guest's boundary is WIT, called in the component model's canonical ABI as any
wit-bindgen lowers it: the `be3:guest` world
(`projects/be3/crates/be-wasm-guest-abi/wit/guest.wit`) and the gpu's (The gpu, below).
`standalone.wat` shows how a module with no generated bindings speaks it. It exports
`be3:guest/program@0.1.0#start`, `#step` and `#shutdown`,
optionally `memory` and `_initialize` or `__wasm_call_ctors`, which its host calls
once before any other export (wasm-ld runs the constructors of a module that exports
neither again in every call), and `cabi_realloc` if it calls an import whose result
holds a list or string, as receiving a frame does: the host writes the answer where that
finds room. During that call the guest may call its host only to `panic`. It may import, each
only if used:

- `be3:guest/host@0.1.0`: `send` and `receive` (the frames of its world,
  projects/be3/guides/type_modules.md), `wake` and `panic`;
- the gpu's imports;
- one memory, not shared (a guest is single-threaded,
  projects/be3/decisions/guests_are_single_threaded.md), and `wasi_snapshot_preview1`.

Nothing keeps such an app's page clear of what is drawn over its edges (a phone's bar): it
reads `screen-request.insets` and lays out what is read and pressed inside them, filling the
rest of its view.

Any other import is answered by a function that fails when called. A Rust
guest implements `be_wasm_guest_abi::Guest` and exports it with
`be_wasm_guest_abi::guest!`; be-sdk's `app!` is one.

### Pure guests

A pure guest imports only `be3:guest/host` and the few `wasi_snapshot_preview1` calls
Rust's std makes: no gpu, library, threads, files or clock. Its WASI is
`projects/be3/crates/be-wasm-pure-wasi`, which every host of one answers through (be-wasm-host,
tabletop-host's wasmi and be-wasm-root-host on the page; be-wasm-guest-host's
`guest.js` answers the same in JavaScript): `random_get` is a ChaCha20 stream
from the seed its host gives it (`Host::with_seed`, zero unless given), so a guest
stays deterministic; `fd_write` to standard output or error reaches the host's log a
line at a time, after the guest's name;
its arguments and environment are empty, the clocks answer ENOSYS, and `proc_exit`
stops it. Any other import is refused when it loads. Every host's answers are held to
RFC 7539's vectors (`be_wasm_pure_wasi::vectors`) by be-wasm-host's tests and, through the
same guest (`projects/be3/crates/be-wasm-host/src/tests/pure_wasi.wat`), be-wasm-root-web-testing's.
It is a `pure_guest_crate`'s `:module` (projects/be3/buck/wasm/defs.bzl), a plain
`wasm32-wasip1` cdylib built in the guests' plan with the apps, not an `app()`. A type module
is one, and so is the input remapper, which runs in the sandbox from its
bytes (projects/be3/guides/apps/runtime.md, Backends); `projects/be3/crates/be-wasm-guest-echo` is
the smallest. The host refuses any other import and caps its memory. The echo
guest is also built linked against the base library (`:app`),
which the sandbox's tests spawn too, with projects/be3/crates/be-sdk-worker-echo as
its worker. A worker module (`be_sdk_worker::worker!`) is an ordinary guest
linked as an app is, with the same exports as any other, and so is a root
guest, which links base and beui to draw with beui
(projects/be3/decisions/a_root_links_beui_as_an_app_does.md).

#### What a type module builds

A type module (`:module`) builds only what its replica runs, with the type crates. It is built in
the guests' plan, so a crate it shares with the apps is compiled once for both, with the apps'
features. Outside a release build the type crate itself is one of them: `:module` links the
library the apps use (projects/be3/guides/type_modules.md, The library). Code only hosts run
(be-block-store) goes in a crate no app or type names rather than behind a feature: one guest
that turns the feature on, as the block stack would, turns it on for all, and the base library
exports whatever it links. From a type module the linker drops what the replica never calls, so
what it shares costs no size and imports nothing more: moving every pure guest from
`wasm32-unknown-unknown` into the plan took the dev type modules
about 1% smaller (November 2026: chat 4,283,048 to 4,220,554 bytes, checklist 3,802,354 to
3,756,188, text 3,912,275 to 3,868,138), and the smallest guests grew by what wasip1's std
formats and reads (the echo guest 36,186 to 88,468). A pure guest may not link wgpu: its `web`
feature, which be-wasm-gpu-guest turns on and the guests' plan unifies, links wasm-bindgen.
So the ABI's wgpu conversions are `projects/be3/crates/be-wasm-gpu-convert`, apart from
`projects/be3/crates/be-wasm-gpu-abi`. What a type module uses, and why:

| crate | type modules use it for |
|---|---|
| be-block-content | the traits, metadata, `Root`, blobs |
| be-block-model, be-lib-sequence | `Document<R>`, text and lists |
| be-block-commit | `MergeResult`, `merge_lines` |
| be-lib-diff, `similar` | where two lists or texts differ, for be-block-model's merges and edits as data; `similar` finds it (projects/be3/decisions/type_modules_keep_similar.md) |
| be-lib-parts, sha2 | `Part`/`PartRef`/`Hash`, `Manifest` |
| be-wasm-schema | the encoding of documents, operations and what crosses the wasm boundary |
| be-block-session | the order (`Sequencer`) and `SessionMessage` the replica runs |
| be-block-protocol, be-block-graph | `SessionState`, `ClientId`, `RelayKind`; graph only for `Access`/`BlockParent` in the protocol, and `WORKSPACE_TYPE` |
| be-sdk-type-api, be-wasm-ops, be-wasm-guest-abi | the protocol and the guest ABI |

be-block, be-lib-search, be-lib-graphemes, the icu crates and unicode-normalization are in no
type module's build. The apps (`wasi_guest`) build be-block through be-sdk, whose frame reads
its built-ins for every editor (projects/be3/decisions/no_crate_splits_inside_dependency_chains.md).
Shrinking what a module ships is projects/be3/decisions/shipped_bundle_size_settings.md.

### The host half

`projects/be3/crates/be-wasm-guest-host` runs guests for every host: `Worker` queues
frames, steps the guest only when frames wait or it woke, and finds a step
past `STEP_TIMEOUT`. It is settled (which be-host's busy, and so `drive settle`,
reads) while no frames wait and no step works on frames the host sent; a step
the guest woke itself for straight after one that took frames counts as working
on them, since an app takes an answer in one step and acts on it in the next.
A guest that wakes itself later, on its own, does not keep it busy, but one that
wakes itself every step never settles, and `drive settle` times out on it with
"has input or a step in flight".
A step that sends nothing wakes the host only while such work is in flight (`waiting`), so it
hears the work ended: once it has, the steps a guest's worker runs on its own (its timers' and
sockets' answers) wake the host only for what they send, or an idle page would draw a frame for
each.
`thread::spawn` runs one on its own thread natively;
`InProcess` runs a guest's Rust in-process for tests; `web::WebGuest` runs one
in a blob worker (`src/guest.js`), which be-host's `app.js` extends for an
editor with libraries, WASI, threads and the gpu. A root linked on the page
(be-wasm-root-host's web `Root`) goes through the same `app.js`, its gpu shim on
a device of the page's own, with a WASI of its own (the page's module keeps
wasi.js): random from the browser, the page's clocks.

## The gpu

An editor's wgpu calls are wasi:webgpu, with `be3:gpu/host` (`wit/host.wit`:
surfaces as canvas contexts and shared images) and `be3:gpu/tickets` (`wit/tickets.wit`:
wasi:webgpu's async calls) beside it in the `be3:gpu` world
(`projects/be3/crates/be-wasm-gpu-abi/wit`; projects/be3/decisions/be3_gpu_is_wasi_webgpu.md). Its
imports are answered on the app's own thread, in the canonical ABI
(github.com/WebAssembly/component-model, `design/mvp/CanonicalABI.md`), and a per-draw call
takes only wasm values.

- `be-wasm-gpu-abi` is the guest's bindings, which wit-bindgen generates, at a pinned version,
  through be-wasm-canonical-bindgen's `guest!`, and what waits on tickets (`tickets.rs`).
- `be-wasm-canonical-bindgen`'s `host!` generates the host's side of the same WIT, used once,
  in be-wasm-gpu-host (`canonical`): a `Host` trait per interface, and for each import the glue
  that lifts its parameters, calls the trait and lowers the result. `gpu_imports!` hands that list to be-wasm-host and be-wasm-gpu-shim,
  which add only how their engine reaches a guest.
- `be-wasm-canonical` is what the glue runs over: a guest's handles, one table for all its
  resources as the ABI has it, and lifting and lowering over any memory. A call that breaks
  the ABI (a bad pointer, handle, case or string) is a trap, which stops the app.
- `be-wasm-gpu-guest` is wgpu's custom backend over the guest bindings. What
  wgpu has no call for is reached through the bindings, or through
  `be_wasm_gpu_guest` functions such as `create_render_pipeline_async`.
- `be-wasm-gpu-host`'s `Gpu` implements it over a real wgpu device. The apps of one device
  share equal pipelines, compared by all they are made of, for as long as one of them holds it
  (`webgpu/shared.rs`): each app asks for its renderer's, which take the driver tens of
  milliseconds a pipeline. One that derives its layout (`auto`) is its app's own.
- be-wasm-host links the glue natively; `be-wasm-gpu-shim` is the same in a
  browser worker. `be-wasm-guest-webgpu` passes every shape the WIT uses, on both
  (be-wasm-host's tests and its `:webgpu-web-test`).

A result that holds lists or strings is written through the guest's `cabi_realloc` once the
call into the `Gpu` is over (`be_wasm_canonical::Owed`), since the guest runs then. A V8
fast-API call may not run the guest, so natively a small wasm function around each such import
calls the host again when something is owed (be-wasm-host's `owing.rs`).

`Gpu` answers both in `src/webgpu.rs`. wasi:webgpu's WIT is not in
the repository: buck2 fetches it pinned by its hash (`:webgpu.wit` in
`projects/be3/crates/be-wasm-gpu-abi/BUCK`) and maps it to `wit/deps/webgpu/webgpu.wit`
for both generators: in be-wasm-gpu-abi itself, and in its `:wit` filegroup,
which be-wasm-gpu-host maps. Read it with
`./scripts/buck build -M all //projects/be3/crates/be-wasm-gpu-abi:webgpu.wit --show-output`.
On wasi:webgpu, each app device keeps the features and limits it asked for
and its own error scopes: the host wraps creates, queue calls, `finish` and
pass `end` in wgpu scopes of all three kinds and files what they catch into
the app's innermost scope of that kind, or its uncaptured errors
(`Gpu::take_logged` when nothing listens, which be-wasm-host and the shim write
to the app's log), settling pops through the poll. Every app device is a view
of one wgpu device, which would take any object and checks only its own
limits, so the host refuses an object of another app device (`Gpu::held`,
every handle looked up inside a call) and checks the app device's lower limits
itself (`webgpu/limits.rs`).

An app's surfaces are canvases: `be3:gpu/host`'s `surface` gives the context
of a surface the host shows, `resize` sizes it, and `present` ends its frame.
A canvas is `rgba8unorm`, `bgra8unorm` or `rgba16float`, never sRGB; beui's
renderers write sRGB-encoded values into it and the host composites them as
they are. Its sRGB twin is the only other view format a canvas takes, and a
host on WebGL cannot view a texture in another format at all, so be-sdk asks
for none.

Every compositor of the host shows premultiplied, sRGB-encoded values in
[0, 1]. A canvas configured otherwise (`alpha-mode` opaque, which is WebGPU's
default; `color-space` display-p3; an rgba16float format, whose extended range
no display the host draws on shows) is drawn, for each present, into rgba8unorm
textures the host keeps beside it, which are what it shows (be-wasm-gpu-host's
`looks.rs`; every present's drawing goes in one submit when the host takes
what was presented, `Gpu::take_presented`, so read a surface only after that):
its alpha taken as 1, display-p3 clipped to sRGB, floats clamped, as browsers
show them on an sRGB display. be-sdk and be-sdk-root ask for premultiplied, so
their canvases are shown as they are.

The app GPU API is meant to be everything JS WebGPU gives a page, with the
host device's optional features and limits, since the same app runs in a
browser (projects/be3/decisions/be3_gpu_matches_webgpu.md), which wasi:webgpu is. What it
lacks, reached from wgpu, is an
`unimplemented!` in `be-wasm-gpu-guest/src/objects.rs`; whatever wgpu marks
`unsafe` is refused for good, since apps are untrusted. A native-only feature
would be added only behind a feature the app checks.

Traps when changing it:

- An app's device has only the features and limits it requested: the guest
  (`features.rs`) refuses one its adapter lacks before asking, and the host
  checks the app's calls against the device it gave.
- Async calls (adapters, devices, maps, `on-submitted-work-done`, pops,
  compilation info, async pipelines, a device's loss and its uncaptured errors)
  are `be3:gpu/tickets`' until the canonical ABI's async settles
  (projects/be3/plans/deferred/wasi_webgpu_async.md); the generators leave out the
  WIT's own. Each answers a ticket, which `poll` settles: it takes the tickets
  the app dropped, which the host lets go of, and answers what settled since the
  last; with `wait` it blocks, natively, until something the app waits for
  settles (a stream or a device's loss never holds it). The host wakes the app
  when one settles or the device is lost, and
  `be_wasm_gpu_abi::tickets::settle` hands what settled to the futures waiting
  and answers callbacks (`be_wasm_gpu_guest::poll`, which be-sdk calls each
  step). The guest polls only while a ticket waits: `poll` reaches the gpu, and
  a host with none stops a guest that does, so an app whose surfaces are not
  rendered must never poll.
  `be_wasm_gpu_guest::wait` polls after blocking until submitted gpu work
  finishes or an async pipeline is made; nothing else (a device's `lost`, a
  stream) holds it.
- An async pipeline is made natively on one of at most two threads of the
  app's own (`webgpu/pipelines.rs`), started with its first and stopped with
  its `Gpu`, inside error scopes that wgpu keeps per thread, so nothing it
  gets wrong reaches the device's uncaptured errors, and a panic in making it
  is contained and answered as an internal error. It settles at the first
  poll after it is made; the shim makes it at once. One asked for on a lost
  device, or made as its device is lost, resolves, as in WebGPU, with an
  invalid pipeline rather than an error.
- Device loss is per app: `Device::destroy` drops only the app's view of the
  host's shared device until it requests a device again. Natively be-host
  restarts every app on a replaced device: its own (`replace_gpu`), and the
  root, which spawns its instances again, on the new one.
- Timestamps are converted to nanoseconds and coarsened to 100 µs on the host
  (`queries.rs`), as Chrome does.
- Render bundles are recorded by the host and replayed at `finish`
  (`bundles.rs`).
- `third-party/rust/overlays/wgpu` patches wgpu so a bundle that fails
  validation reaches the device's error sink, and so occlusion queries work in
  the browser; refresh or drop it when wgpu is upgraded.

`example-gpu-calls` in be-wasm-host times the per-draw calls
(projects/be3/guides/performance.md).
