# WIT describes the wasm boundary, and Rust what travels inside it

The boundary is built so (projects/be3/guides/app_libraries.md, The raw app interface). What is
left of the frames: projects/be3/plans/unified_serialization.md.

Two layers, each described one way:

- **The boundary** is WIT: what a guest imports and exports as wasm functions. That is
  wasi:webgpu, pinned as published (projects/be3/decisions/be3_gpu_is_wasi_webgpu.md), with `be3:gpu/host`
  beside it, and small worlds of our own: `be3:guest` for sending and receiving frames, waking,
  panicking and the guest's entry points, and `tabletop:game` for a game's module. Guests bind them with upstream wit-bindgen, and hosts answer
  the component model's canonical ABI, its async built-ins included, natively and in the
  browser with nothing wrapping the guest. So a guest is already a component's core module,
  and once guests can run as real components (on V8, natively and in the browser), wrapping
  it is the change.
- **What travels in the frames** is Rust: every protocol of our own (apps, type modules, host
  services, the root, the server) is `#[interface]` traits and `#[derive(Schema)]` types in
  be-wasm-schema's encoding, with ids from `schema.lock`. A description of them for readers in
  other languages is generated, not written.

## Why

- **A standard is worth keeping as it is.** wasi:webgpu's value is that someone else maintains
  it, with tools and guest crates around it; restating it in Rust would mean following its
  changes by hand. The raw world is a handful of functions, and in WIT any language's
  `wit-bindgen` can bind it.
- **Our protocols need what WIT cannot say**: ids that a lockfile holds, must-understand
  members, kept unknown fields, migrations by code, and document semantics. In WIT these would
  be a dialect read from doc comments; in Rust they are attributes, and the stack's own types are
  used directly, with no `with` mapping kept in step by hand.
- **One way per layer**: the two languages never describe the same thing.
- **The component model later.** Matching its ABI and conventions now (canonical-ABI imports,
  `cabi_realloc`, resources as handles, versioned packages, its names for worlds and exports),
  and listing where we cannot yet (below), keeps adopting it a
  change of runtime and bindings, not of every guest.

## While it is not the component model

- No import or export a component could not have: every function's signature is one a WIT
  world gives.
- We answer the canonical ABI as the spec says (alignment, `cabi_realloc`'s arguments, UTF-8
  strings, async built-ins).
- Packages are versioned (`@0.1.0`) as WIT's are, and nothing is frozen until a format is
  (projects/be3/guides/frozen_formats.md).

What the component model has that we only imitate, and adopting it would change (add to it as
more is found):

- Our protocols' async: the be-wasm-ops kernel inside frames, against components' own async
  calls and streams.
- How a guest's libraries are linked (`dylink.0`), against components' composition.
- WASI itself: be-wasm-pure-wasi answers preview 1.

## Rejected

- **WIT for everything**, as it was: our protocols' evolution rules would live in a WIT dialect
  no other tool reads.
- **Rust for everything**, the GPU included: we would maintain a copy of wasi:webgpu.
- **Running guests as components now**: V8 does not run components itself, guests run on V8
  everywhere (projects/be3/decisions/guests_run_on_v8.md), and a component runtime would add a layer to every
  per-draw GPU call (projects/be3/decisions/be3_gpu_is_wasi_webgpu.md).
