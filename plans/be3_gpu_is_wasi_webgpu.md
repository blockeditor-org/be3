# be3:gpu is wasi:webgpu

Depends on: none.

decisions/be3_gpu_is_wasi_webgpu.md: an app's gpu is wasi:webgpu 0.3.0-rc.2 (pinned and
fetched, never copied into the repository), beside a small `be3:gpu/host` interface for
surfaces and shared images (guides/app_libraries.md, "The gpu"). What is left; each step lands
on its own.

## 1. Guests bind with wit-bindgen; hosts answer the canonical ABI

An app's wasi:webgpu calls are the component model's canonical ABI, so an app built against
wasi:webgpu by anyone's tools is the core module of a component, and runs on our hosts
unwrapped: natively, its imports are V8 functions (fast-API calls where the flattened signature
allows); in a browser worker, JS functions in the instance's import object, as the shim's are
now. No component runtime runs: the hosts lift and lower as the spec says.

Today apps reach wasi:webgpu through be-wasm-ops-bindgen's local generator (`src/local.rs`),
as tickets and one poll; the host behind it stays, and 1a and 1b replace how its calls arrive.

- **1a. Synchronous calls.** Guests: upstream `wit-bindgen`, at a pinned version, over the
  pinned webgpu.wit and `be3:gpu/host`. Hosts: lifting and lowering generated from the same
  WIT, natively and as the shim's JS, following the canonical ABI exactly: parameters flattened
  up to its limit and passed in memory past it, results past one value through a return
  pointer, strings UTF-8 as pointer and length, lists, options, results and variants with its
  discriminants and alignment, records laid out in memory, resources as owned and borrowed
  handles in a table per resource type with their `[resource-drop]` imports, and returned lists
  and strings written through the guest's `cabi_realloc`. Per-draw calls (`draw`,
  `set-vertex-buffer`, `set-pipeline`, `set-bind-group`) stay flat wasm values with no
  encoding. Test with a guest built by wit-bindgen that passes every shape the WIT uses, run
  natively and on the web.
- **1b. Async.** WASI 0.3's async funcs, `future` and `stream`, as the canonical ABI lowers
  them: async imports answering subtasks, and the built-ins a guest imports for them (waitable
  sets, `subtask.drop`, `stream.*` and `future.*`, `task.return`, `context.get`/`set`),
  implemented by both hosts, enough for wasi:webgpu's async funcs (adapter and device requests,
  `map-async`, `on-submitted-work-done`, `pop-error-scope`, async pipelines) and its
  uncaptured-error stream. The guest runs wit-bindgen's async support beside
  `be_wasm_ops::guest`'s executor, both driven by the guest's step; the host wakes the app when
  anything settles, as it does for frames. Until 1b lands, the async calls keep the ticket
  lowering, the one way an app's gpu calls differ from a component's, and be3:gpu/host's
  surfaces and the sync calls do not wait on it.

## 2. Taking a later wasi:webgpu

When upstream moves (a new release candidate or a release), change the `http_file`'s URL to
the new commit and its `sha256` and `size_bytes` to the new file's, regenerate, and fix the
host and guest; record the version in decisions/be3_gpu_is_wasi_webgpu.md. Rust that names
the interface's module takes it from `be_wasm_gpu_abi::embed::webgpu::MODULE`; what cannot
names the version itself, and changes with it:

- the WIT that imports or uses it: be-wasm-gpu-abi's `wit/world.wit` and `wit/host.wit`, and
  be-sdk-api's `wit/app.wit`;
- the generator's lists, which are literals: `local` in be-wasm-gpu-abi's `src/lib.rs`, and
  `uses` and `local` in be-sdk-api's `src/lib.rs`;
- the raw apps, which are wat: be-wasm-host's `src/tests/standalone.wat` and
  be-wasm-root-host's `src/tests/painter.wat`.

## 3. Asynchronous pipelines in the browser

Natively the host makes `create-*-pipeline-async`'s pipelines on threads of the app's own
(be-wasm-gpu-host `webgpu/pipelines.rs`). The shim still makes them at once. Making them
through the browser's `createRenderPipelineAsync` and `createComputePipelineAsync` waits on
wgpu: its webgpu backend gives the browser's objects only for devices, queues, buffers,
textures and views (`as_webgpu`), so the shim can reach neither the shader module and layout a
pipeline is made from nor make a `wgpu::RenderPipeline` from the browser's. Take it once wgpu
can do both.

## 4. One poll per app

Each ticketed local interface has its own `[poll]`; an app's executor would rather make one
call per wake for all of them. wasi:webgpu is the only ticketed interface, so this waits until
there is a second.

## Reading the pinned WIT

The file is not in the repository. To read it, build its target and open the path buck2
prints:

```sh
./scripts/buck build //crates/be-wasm-gpu-abi:webgpu.wit --show-output
```

guides/app_libraries.md ("The gpu") says the same.

## Not in wasi:webgpu, and deferred

External textures and `copyExternalImageToTexture` (plans/deferred/app_libraries.md, "External
textures"): when they come, they go in `be3:gpu/host`.

Wide-gamut and HDR displays: no display the host draws on shows display-p3 or extended range
yet, so be-wasm-gpu-host's `looks.rs` clips such a canvas to sRGB. When one does, its
compositor shows the canvas as it is instead.
