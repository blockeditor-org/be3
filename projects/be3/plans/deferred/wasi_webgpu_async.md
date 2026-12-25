# wasi:webgpu's async calls in the canonical ABI

Depends on: none.

Set aside from projects/be3/plans/be3_gpu_is_wasi_webgpu.md until WASI 0.3's async canonical ABI and a
wasi:webgpu release built on it have stopped changing: before starting, check upstream (the
component model's `CanonicalABI.md` and wasi-gfx's releases) and move the pin
(projects/be3/plans/be3_gpu_is_wasi_webgpu.md, "Taking a later wasi:webgpu") to that release. What it buys
is conformance, so that an app built against wasi:webgpu by anyone's tools runs here
unwrapped; the calls it covers run when an app starts or creates a pipeline, never per draw,
so the tickets that stand in for them (`be3:gpu/tickets`) cost nothing meanwhile.

## Steps

1. **Async.** WASI 0.3's async funcs, `future` and `stream`, as the canonical ABI lowers
   them: async imports answering subtasks, and the built-ins a guest imports for them (waitable
   sets, `subtask.drop`, `stream.*` and `future.*`, `task.return`, `context.get`/`set`),
   implemented by both hosts (natively and as the shim's JS), enough for wasi:webgpu's async
   funcs (adapter and device requests, `map-async`, `on-submitted-work-done`,
   `pop-error-scope`, async pipelines) and its uncaptured-error stream. The guest runs
   wit-bindgen's async support beside `be_wasm_ops::guest`'s executor, both driven by the
   guest's step; the host wakes the app when anything settles, as it does for frames. Test both
   hosts against upstream's async test cases, not only wasi:webgpu's calls. Done when
   `be3:gpu/tickets` is gone and be-wasm-canonical-bindgen leaves no function out.
