# be3:gpu is wasi:webgpu

An app's gpu is `wasi:webgpu` (github.com/WebAssembly/wasi-gfx, `wit/webgpu.wit`), pinned
and fetched at build time, never copied into the repository, beside one small `be3:gpu` interface for what an app needs from its
host and wasi:webgpu leaves out. It replaces `be3:gpu/device`, the hand-written interface
shaped after it. It is the means to projects/be3/decisions/be3_gpu_matches_webgpu.md: an app gets what JS
WebGPU gives a page. projects/be3/plans/be3_gpu_is_wasi_webgpu.md is the work.

The pinned version is 0.3.0-rc.2 (commit `6a776bada0b66d3dbf9da304a49ff2947ce4e1f8`): buck2
fetches that commit's `wit/webgpu.wit` by its URL and checks its sha256, and the generator
reads the fetched file. It is never patched. Moving to a later one is a deliberate change,
made like any other ABI change: a new URL and sha256.

The `be3:gpu` interface beside it holds:

- the host's surfaces: a `gpu-canvas-context` for a surface id, with `resize`, `present` and
  `age` (wasi:webgpu has the context resource but no way to get one, and its configuration
  has no size);
- `import-texture`, a `gpu-texture` for an image the host shares under an image id.

`take-error`, `poll`'s hand-written `settled` record and the free functions go: errors are
wasi:webgpu's error scopes and uncaptured-error stream. Its async funcs, futures and
streams are to settle as the canonical ABI's async does; until that ABI stops changing they are
the plain funcs of a second interface of ours, `be3:gpu/tickets`, which answer tickets that one
`poll` settles.

Apps bind it with upstream `wit-bindgen`, and the hosts answer the component model's canonical
ABI, natively and in the browser, with no component runtime and nothing wrapping the guest.
The hosts' side is generated from the same WIT, once for both (be-wasm-canonical-bindgen).
wit-bindgen's generator runs from a macro of ours rather than its own `generate!`, which writes
the absolute path of the WIT into the crate: buck2 compiles a crate's metadata and its code in
different directories, so the two did not match and nothing linked.

## Why

- **It covers WebGPU.** It is generated from the spec's WebIDL (`generate/`, webidl2wit) and
  was regenerated against the spec in 2026. It has everything the gap audit of
  `be3:gpu/device` found missing: error scopes, their kinds and uncaptured errors, the
  adapter and its info, the device descriptor, the preferred canvas format and WGSL language
  features, async pipelines, every feature, limit and format up to `subgroups`,
  `texture-formats-tier1/2`, `texture-component-swizzle`, `max-draw-count`, compilation
  hints, labels on every object, full canvas configuration, and several devices. Hand-keeping
  our own copy current would redo that generator by hand, and fall behind.
- **It is the standard we would move to.** Its funcs, records and resources are the ones a
  component-model host would ship, and an app bound by wit-bindgen in the canonical ABI is a
  component's core module, so moving to the component model wraps apps rather than rebinding
  them, and an app built by anyone's tools runs here.
- **Its shape costs little more per draw.** Per-draw calls (`draw`, `set-vertex-buffer`,
  `set-pipeline`) take scalars, borrows and options of them, which the canonical ABI passes as
  flat wasm values, natively as V8 fast-API calls. `set-bind-group`'s `option<list<u32>>`
  flattens to a tag, a pointer and a length, and its `result` returns through a pointer. Its
  error holds a string, which only the guest's `cabi_realloc` has room for and a fast call may not
  call, so natively such an import is a small wasm function that makes the fast call and an
  ordinary one only when a string or list is owed (be-wasm-host's `owing.rs`). It costs
  about 100 ns, where an ordinary call every time cost 260, and the ABI before this one, which
  returned 0 or the length of an error to fetch, 60; in Chromium it went from 83 to 146. That is
  0.04 to 0.06 ms per thousand calls, accepted as the price of the standard signature; the
  other calls cost about what they did. What is
  shaped differently (limits and features as resources with a getter each, pipeline
  constants as a resource) runs only when an app starts or creates a pipeline.

## What it costs

- It is a Phase 2 proposal at a release candidate, and it has had breaking changes in 2026
  (it dropped graphics-context and surface, and moved to WASI 0.3's async). Pinning one
  commit by its hash keeps that churn out until we choose to take it.
- The build fetches it from raw.githubusercontent.com, so a fresh build needs that host (as
  it needs others for toolchains), and the file is not in the repository to grep: an agent
  reads it by building its buck target (projects/be3/plans/be3_gpu_is_wasi_webgpu.md, "Taking a
  later wasi:webgpu").
- It uses WASI 0.3's `async` funcs, `future` and `stream`, whose canonical ABI needs
  built-ins (waitable sets, subtasks, streams, futures, `task.return`) that a component runtime
  provides and V8 does not: both hosts are to implement them
  (projects/be3/plans/deferred/wasi_webgpu_async.md, set aside until that ABI stops changing). Until they
  do, `be3:gpu/tickets` stands in for them, so until then an app's binary runs only on
  our hosts.
- Lifting and lowering by the canonical ABI is ours to write and keep to the spec, natively
  and in the shim.
- It has no `copyExternalImageToTexture` or external textures. Both stay deferred
  (projects/be3/plans/deferred/app_libraries.md, "External textures"), and when they come they belong in
  the `be3:gpu` interface beside it.

## Rejected

- **Our own lowering** (be-wasm-ops-bindgen's `local` generator: flat values where it could,
  postcard where it could not, tickets and one poll for async). A binary built against it runs
  only on our hosts and its bindings are ours to keep; the canonical ABI costs no more per draw.

- **Keeping `be3:gpu/device` and filling its gaps** (the plan this replaces). It would end
  as a hand-written copy of wasi:webgpu with different names, kept current with the spec by
  hand.
- **Running it under the component model** (wasmtime or jco transpiling). Apps run on V8
  natively and in browser workers, with the gpu answered on the app's own thread by fast
  host calls; a component runtime adds a layer to every per-draw call and does not exist
  for a browser worker.
- **Vendoring a copy.** A copy in the repository invites edits and drifts from the commit it
  claims to be; a fetched file checked by its hash is the upstream file by construction.
- **Editing the pinned WIT** (dropping the record resources, adding a canvas constructor,
  making async funcs sync). What wasi:webgpu lacks goes in our own interface beside it,
  so the pinned file stays the upstream file.
