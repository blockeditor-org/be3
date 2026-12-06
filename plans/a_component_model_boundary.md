# A component-model boundary: the wasm boundary in WIT, answered as a component's would be

Depends on: none at the plan level; see each step.

decisions/wit_describes_the_wasm_boundary_and_rust_the_frames.md: the wasm boundary is WIT,
bound by wit-bindgen and answered in the component model's canonical ABI, so guests
become real components later (perhaps years from now, once V8 and the browser can run them)
with little change; our own protocols are Rust, inside the frames
(plans/unified_serialization.md).

The boundary has two parts. The GPU is moving to wasi:webgpu, bound in the guest by upstream
wit-bindgen and answered by both hosts in the canonical ABI, its async built-ins included
(plans/be3_gpu_is_wasi_webgpu.md, step 1). The rest is the pure-guest ABI: Rust constants in
`crates/be-wasm-guest-abi` (`host_send`, `host_receive`, `host_wake`, `host_panic`;
`app_start`, `app_step`, `app_shutdown`).

## Rules while it is not the component model

- No import or export a component could not have: every function's signature is one a WIT
  world gives.
- We answer the canonical ABI as the spec says (alignment, `cabi_realloc`'s arguments, UTF-8
  strings, async built-ins); where we cannot yet, the difference is listed under Notes.
- Packages are versioned (`@0.1.0`) as WIT's are, and nothing is frozen until a format is
  (guides/frozen_formats.md).

## Steps

1. **The raw world in WIT.** `be3:guest`, a versioned package: imports to send and receive
   frames, wake and panic, and the exports a guest's host steps it through, named and typed as
   a component's would be. Guests bind it with wit-bindgen; hosts answer it in the canonical
   ABI with the lifting and lowering the GPU plan's step 1 generates, so a frame the host
   returns is written through the guest's `cabi_realloc`, rather than into a buffer the guest
   guessed the size of and asked again (`host_receive` today). plans/unified_serialization.md
   step 8 encodes straight into guest memory through this same write. Every host answers it
   (be-wasm-host, the browser's `guest.js` and `app.js`, tabletop-host's wasmi,
   be-wasm-root-host), and be-wasm-guest-abi's constants go.
   Depends on: plans/be3_gpu_is_wasi_webgpu.md, step 1a (the canonical ABI's lifting and
   lowering).
2. **be-wasm-ops-bindgen goes.** With wasi:webgpu bound by wit-bindgen and every protocol of
   ours an `#[interface]`, neither its `local` mode nor its op mode is left: the crate,
   be-wasm-ops-local-test and be-wasm-ops' `test-wit` and `wit/shared.wit` are deleted, and
   decisions/guest_calls_are_async_ops_except_local_ones.md is rewritten to say how guest calls
   travel then.
   Depends on: plans/be3_gpu_is_wasi_webgpu.md, step 1 (be-wasm-gpu-abi off the `local` mode);
   plans/unified_serialization.md, steps 5a and 5b (the server protocol and `be3:sandbox`, its
   last op-mode users).

## Notes: what the component model has that we only imitate

Nothing to build until the component model can be adopted; this says what adoption changes. Add
to it as more is found.

- Our protocols' async: the be-wasm-ops kernel inside frames, against components' own async
  calls and streams.
- How a guest's libraries are linked (`dylink.0`), against components' composition.
- WASI itself: be-wasm-pure-wasi answers preview 1.
