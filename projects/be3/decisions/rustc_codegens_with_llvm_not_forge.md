# rustc generates code with LLVM, not Forge

Every crate is compiled with rustc's own LLVM backend. Forge (github.com/0xtlt/forge), a
codegen backend that rustc loads with `-Zcodegen-backend`, was tried in December 2026 at its
v0.1.6 and is not used: it miscompiled our code for wasm, crashed rustc on another crate, and
needs a newer rustc than the one the build pins.

## What was measured

Forge's 1.99.1 backend was run on a stock rustc 1.99.1 with cargo, through a `RUSTC_WRAPPER`.
The wrapper added the backend and `RUSTC_BOOTSTRAP=1` to every crate but build scripts and
proc-macros, and logged each rustc's CPU. Cargo still builds most of the workspace once
be-wasm-gpu-abi's `wit/deps/webgpu/webgpu.wit` is fetched; ghostty's build script (zig) and
tree-sitter's on wasm (clang for wasm32) do not build. The machine had 4 cores, and the
profiles were cargo's: opt-level 0 on Linux, the `app` profile on wasm32-wasip1. CPU s, the
same crates in each pair:

| build | crates | LLVM | Forge | change |
|---|---|---|---|---|
| Linux, be-host-stack, beui and be-block-store with tests | 646 | 915 | 682 | -25% |
| of which first-party | 129 | 521 | 325 | -38% |
| Linux, five more crates' tests | 172 | 350 | 221 | -37% |
| wasm opt-level 1, checklist and three crates' tests | 338 | 853 | 309 | -64% |
| of which first-party | 75 | 557 | 142 | -75% |
| wasm opt-level 2, checklist and text | 193 | 625 | 245 | -61% |

Peak memory per rustc was about the same, mostly 5-10% lower.

Tests run against what each backend built (CPU s):

| tests | LLVM | Forge |
|---|---|---|
| Linux opt 0: be-block-keys | 62.6 | 5.1 (Forge optimises at opt-level 0) |
| Linux opt 0: be-block-model, beui-core, be-lib-sequence | 16.2 | 14.7 |
| wasm opt 1 under node's WASI: be-block-keys | 2.3 | 10.5 |
| wasm opt 1: be-block-model, be-lib-sequence | 4.6 | 5.0 |
| wasm opt 2: be-block-keys | 2.1 | 8.9 |

Forge's wasm modules were 5-19% smaller.

## Why not

- **It miscompiles.** At opt-level 2 on wasm32-wasip1, be-block-model's
  `random_edits_from_several_clients_converge_on_one_tree` fails its convergence assertion
  (projects/be3/crates/be-block-model/src/fuzz.rs) on every run with `--nocapture`, 12 of 12, and on some
  full runs. The LLVM build passed in all of about 70 runs. Neither be-block-model nor
  be-lib-sequence has `unsafe`, so the fault is Forge's. A wrong CRDT merge that depends on
  what else the module does is the worst kind of bug to ship, and a test that only fails
  sometimes looks like a flake.
- **It crashes.** Compiling beui-lucide for wasm32-wasip1 at opt-level 1 overflows rustc's
  stack in Forge's wasm ABI lowering (`forge_wasm::abi::lower_decl_sig`, recursing), on every
  run. `RUST_MIN_STACK=67108864` gets past it.
- **Its rustc is not ours.** A codegen backend must be built against the exact rustc that
  loads it. Forge ships backends for 1.99.1, 1.100.1 and nightly-2026-11-13 and the build pins
  1.98.0 (third-party/dependencies.json), so each toolchain update would wait for a Forge
  release for that version.
- **It is slower where tests spend their time.** Guest code ran 10-15% slower on wasm, and
  be-block-keys' crypto about 4 times slower, at opt-level 1 and at 2. The host tests run the
  apps as wasm, and they are a third of a verify's work.

## What it would save

A verify after an edit to be-wasm-schema did 2,700 of its 6,152 execution s in rustc
(December 2026). Forge makes no difference to 379 s of metadata and 115 s of checks, or to the
linking in 914 s of `link` actions (test harnesses and programs). It would speed up the
codegen in the rest, 860 s of rlibs and 416 s of wasm cdylibs, by the shares above. That is
about 700-1,000 execution s (12-16%, 45-60 s of wall time on the build server), before the
slower guests take some of it back in the host tests.

## Reopen when

A Forge release that runs be-block-model's tests and the app tests on wasm at opt-level 1
and 2 without a failure, for the rustc the build pins. Try it then as above, and in buck as an
input to the rustc toolchain (68 MB) with `-Zcodegen-backend` and `RUSTC_BOOTSTRAP=1` for every
crate but proc-macros and build scripts.
