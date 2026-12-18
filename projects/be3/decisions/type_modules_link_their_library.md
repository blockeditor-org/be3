# A type module links its type crate's library

A type crate (`be-type-*`) compiles once for wasm: its `:module` is `:wasm`, a cdylib whose
root is projects/monorepo/buck/wasm/type_module.rs, one `be_sdk_type_guest::type_module!(types::BlockTypes)`
over the crate's library (`type_module` in projects/monorepo/buck/wasm/defs.bzl). Outside a release build that
is the library the apps already compile, at opt-level 0 on wasm (`OPT_LEVELS["type"]` in
projects/monorepo/buck/platforms/profile.bzl); a release build links `:release-library`, the crate again at `s`,
so the apps' copy stays at 3. The crates have no `module` feature: nothing that links the
library exports a guest.

## Why

Until December 2026 each type crate compiled as its library for the apps (opt-level 1) and
again as `:wasm` with a `module` feature that exported its entry points (opt-level 0). After an
edit to a foundational crate the libraries took 288 execution s of verify beside the `:wasm`
compiles. Measured here (4 cores, CPU s):

| | library | `:wasm` | total |
|---|---|---|---|
| be-type-logic-grid before | 52 (opt 1) | 10.5 | 62.5 |
| be-type-logic-grid after | 10.3 (opt 0) | 0.4 | 10.7 |
| be-type-text before | 18 (opt 1) | 4.1 | 22 |
| be-type-text after | 4.1 (opt 0) | about 0.4 | 4.5 |

The dev modules' exports and imports are the same as before, and their size within 0.1%.

## What it costs

- App tests that run much of their type crate run it at 0 rather than 1 (each 2 or 3 runs
  here): be-app-database's 12.6 CPU s to 15.0, be-app-text's 8.8 to 10.1, be-app-infinite-canvas's
  about 59 to 64. Host tests ran their type modules at 0 already.
- The release checklist module grew from 2,615,209 bytes to 2,644,877 (1.1%): the crate reaches
  the cdylib as an rlib rather than being compiled into it.

## Rejected

- The thin crate over the library at member's opt-level 1: no app test gets dearer, but it
  saves only the `:wasm` compiles (10.5 of logic-grid's 62.5 CPU s), not the library's.
- Keeping the `module` feature for a release-only `:wasm` compiled as before, which leaves
  the release module byte for byte as it was (25 bytes apart): two ways a type module exports
  its guest, a `#[cfg]` line in every type crate, and a release path verify never builds, for
  1% of a release module.
- This is not the pilot projects/be3/decisions/app_tests_compile_with_their_app.md rejected: that split an
  app's tests from its crate, which needed private items made `pub`. A type module needs only
  `BlockTypes`, which `be_block_types!` already makes public.
