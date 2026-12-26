# Dev builds compile apps at opt-level 0

Outside a release build, apps, their test modules and type modules' own crates compile at
opt-level 0 and the workspace crates under them, for wasm, at 1 (`OPT_LEVELS` in `projects/monorepo/buck/platforms/profile.bzl`); only third-party crates get the app
profile's 2, which their cache hides. Test modules are precompiled with Cranelift's
optimizations off (`--quick`).

## Why

A change under beui recompiles every app, so the app profile's cost is paid on almost every
change.

## Rejected

- Compiling apps at the app profile's opt-level 2 in dev builds: that was a third of the CPU
  a change to `be-lib-geometry` cost `./scripts/verify`.
- Test modules and type modules at 1 (until December 2026): five times the compile of 0, for
  tests that took the same CPU (be-app-database's test module 149 CPU s against 29).
- The workspace crates under the apps at 0: about four times cheaper to compile, but the host
  tests that run them took a third more CPU, as much as the compiles saved.

## Since

November 2026: every guest now runs on V8 and precompilation was removed (projects/be3/decisions/guests_run_on_v8.md),
so test modules are no longer precompiled and `--quick` is gone; V8 compiles each module as it
loads. The opt levels still stand.
