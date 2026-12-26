# rustc generates code with LLVM, not Forge

Every crate is compiled with rustc's own LLVM backend. Forge (github.com/0xtlt/forge), a
codegen backend that rustc loads with `-Zcodegen-backend`, was tried in December 2026, last at its
v0.2.3, and is not used: it cannot make the position-independent wasm that every linked app is, it
still crashes rustc on one of our crates, it needs a newer rustc than the one the build pins, and
what it would save on the host alone is small. Its miscompile of be-block-model, found in v0.1.6,
is fixed.

## What was measured

The release's 1.99.1 backend was run on a stock rustc 1.99.1 with cargo, through a `RUSTC_WRAPPER`.
The wrapper added the backend and `RUSTC_BOOTSTRAP=1` to every crate but build scripts and
proc-macros, and logged each rustc's CPU. be-wasm-gpu-abi's `wit/deps/webgpu/webgpu.wit`, V8, the
WASI sysroot and Ghostty's archive came from our CDN. The machine had 4 cores, the backends were
built one after the other with nothing else running, and the profiles were cargo's: `dev` on Linux
(third-party crates at opt-level 0, where buck uses 1), `app` on wasm32-wasip1. wasm was built with
`RUST_MIN_STACK=67108864` (below). CPU s, the same crates in each pair:

| build | rustc runs | LLVM | Forge | change |
|---|---|---|---|---|
| Linux, most of the workspace with tests | 1,415 | 1,964 | 1,408 | -28% |
| of which first-party | 446 | 1,325 | 841 | -37% |
| wasm opt-level 1, about 150 crates with tests, three apps' too | 698 | 2,354 | 1,004 | -57% |
| of which first-party | 310 | 1,931 | 724 | -63% |
| wasm opt-level 2, the same | 698 | 3,722 | 1,563 | -58% |
| of which first-party | 310 | 3,239 | 1,258 | -61% |

Peak memory per rustc was about the same (within 5%), and the wasm modules were 27-29% smaller.

Tests run against what each backend built, one at a time, median of three (CPU s):

| tests | Linux LLVM | Forge | wasm opt 1 LLVM | Forge | wasm opt 2 LLVM | Forge |
|---|---|---|---|---|---|---|
| be-block-keys | 53.5 | 52.8 | 2.1 | 9.9 | 2.1 | 8.9 |
| be-block-model | 8.7 | 8.2 | 3.2 | 3.9 | 3.0 | 2.9 |
| be-lib-sequence | 5.0 | 4.3 | 1.3 | 1.2 | 1.2 | 1.1 |
| be-app-database | 28.2 | 20.4 | 11.0 | 10.5 | 10.0 | 9.8 |
| be-app-text | 21.2 | 15.5 | 8.8 | 8.3 | 7.8 | 8.4 |

The wasm tests ran in be-sdk-test-runner, linked standalone.

No result differed between the backends:

- be-block-model's `random_edits_from_several_clients_converge_on_one_tree` with `--nocapture`
  passed 25 of 25 at opt-level 1 and at 2, and all the crate's tests 25 of 25 at each. v0.1.6, built
  from source as a control, still failed 12 of 12 at opt-level 2.
- 273 test programs on Linux: over 5,500 tests, the same ones passing and failing, and 285 paintings
  byte for byte the same.
- About 150 test programs on wasm at each of opt-level 1 and 2: 1,366 tests, and 89 paintings byte
  for byte the same.
- 3,000 random inputs to be-block-model's fuzz target on Linux failed on the same 23 (a bug of
  ours), and seeded runs of the three fuzz targets, ChaCha20-Poly1305 and a mix of arithmetic,
  floats, sorting, maps and formatting printed the same hashes, on Linux and on wasm at 1 and 2.
- Building twice gave the same bytes, with `-Zthreads=8` and without, and a crate's `-Zno-codegen`
  metadata has the hash of its rlib.

Unwinding and line tables work on Linux; a backtrace leaves out inlined functions' frames.

## Why not

- **No position-independent wasm.** Forge ignores `-Crelocation-model=pic` for wasm32 without a
  word and emits absolute addresses (`R_WASM_MEMORY_ADDR_SLEB`), which rust-lld refuses in a
  `-shared` link. beui's library, every linked app and every app's tests are linked that way
  (projects/be3/guides/app_libraries.md). Its own `forge` command gives such crates to LLVM. That leaves
  only type modules and other standalone guests, whose crates the apps share, so they would be
  compiled twice.
- **It crashes.** A `match` on 1,500 string literals overflows rustc's stack in
  Forge for wasm32 at any opt-level: beui-lucide does on every run, at 1 and at 2.
  `RUST_MIN_STACK=67108864` gets past it. Linux is not affected.
- **Its rustc is not ours.** A codegen backend must be built against the exact rustc that
  loads it. Forge ships backends for 1.99.1, 1.100.1 and nightly-2026-11-13 and the build pins
  1.98.0 (third-party/dependencies.json). Its source does not compile for 1.98.0: 52 errors are
  left after the renames, all in rustc's internals. Our workspace builds on 1.99.1 with cargo
  unchanged, but each later toolchain update would wait for a Forge release for that version.
- **Crypto is slow on wasm.** be-block-keys' tests took over 4 times as long as with LLVM, at
  opt-level 1 and at 2. Other guest code took between 13% less and 23% more.

## What the host alone would save

Forge on Linux only, for dev and test builds, passes everything above. A verify after an edit to
be-wasm-schema did 2,700 of its 6,152 execution s in rustc (December 2026), of which 860 s was the
codegen of rlibs, for the host and for wasm together. If half of that is the host's, 37% of it is
about 160 execution s, under 3% of the verify. For that, every host test would run code from another
backend than the one that ships, and the toolchain pin would follow Forge's releases.

## Reopen when

A Forge release makes position-independent wasm32 objects, compiles beui-lucide without a larger
stack, and has a backend for the rustc the build pins. Try it then as above, and in buck as an
input to the rustc toolchain (30 MB) with `-Zcodegen-backend` and `RUSTC_BOOTSTRAP=1` for every
crate but proc-macros and build scripts.
