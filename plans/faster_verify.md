# A faster `./scripts/verify` after an edit to a foundational crate

Depends on: none.

A one-line public addition to `be-wasm-schema` (beneath 156 Linux and 151 `wasi_guest` crates)
took `./scripts/verify` 14 min 40 s on an otherwise idle build server in December 2026; the same
verify fully cached took 60 s. The build is CPU-bound: of the 875 s critical path, 600 s were
actions waiting for one of the worker's 16 slots, so wall time follows total work, about
`execution seconds / 16`.

## Where it went

From that run's event log (`target/verify-events.json-lines`, each action's
`execution_time_us`, which is wall time under the run's own load): 2,919 actions ran, 10,170
execution seconds.

| Work | Execution s | Share |
|---|---|---|
| rustc for `wasi_guest`: 32 app test modules 1,393; 64 `:wasm` (apps 487, type modules 341); 191 libraries 916 | 3,140 | 31% |
| Painting tests: 211 host tests 2,588; app tests 309; others | 3,010 | 30% |
| rustc for Linux: 122 test harnesses 659, rlibs 468, metadata 256, check pass 127 | 1,550 | 15% |
| be-host's `:web-dist` (`wasi` 632, `wasm32_bindgen` 30, wasm-bindgen 18) | 680 | 7% |
| The host tests' 26 code-cache genrules, 25.2 s each | 656 | 6% |
| Other tests (`test_run`): be-block-client 132, be-host-stack's 290 parts 290 | 630 | 6% |
| beui's HTML core (`wasi_html` 286, `linux_x86_64_html` 143) | 430 | 4% |

Across every configuration, pipelining's `-Zno-codegen` metadata compiles were 670 s of the
rustc time: each repeats the frontend of the rlib compile beside it.

The critical path was the metadata chain be-wasm-schema, be-wasm-ops, be-lib-ui-types,
beui-types, beui-text-layout, beui-core, beui-view, the two component layers, beui-dock,
beui-dock-host, beui-inspector, beui-host, be-host-wayland, be-host-desktop, then be-host's rlib
and link, a code-cache genrule and the slowest host test.

## Steps, by payoff

Execution seconds saved are against the 10,170 above, each measured as "How it was measured"
says. Steps 1 to 5 together come to about 3,700 s, a little over a third: roughly 9 minutes for
the same edit. Reaching about 3 minutes takes step 6 as well, since the host tests are then
about a third of what is left.

### 1. Compile app test modules at opt-level 0

`OPT_LEVELS["app_test"]` in buck/platforms/profile.bzl is 1 on wasm. Since the test modules link
against the app libraries, that costs five times the CPU of 0 and saves no test time:

- be-app-database's test module: 149 CPU s at 1, 29 CPU s at 0 (rustc and its link, run here).
- The tests, from their run-test lines, at 1 then 0: database 8.9 and 8.8 CPU s,
  infinite-canvas 33.0 and 35.6, desktop 22.6 and 24.4, beui-demo 37.6 and 34.7; every painting
  the same.

About 1,100 s. Change the entry, its comment, and decisions/dev_builds_compile_apps_unoptimized.md,
whose reason for 1 was measured when a test module still held its dependencies.

### 2. Remove the host tests' code cache

`_code_cache` in crates/be-host-tests/apps.bzl runs each staged host for a fixed 25 s
(`timeout -s INT 25`) so its tests can read V8's TurboFan code. It saves the tests nothing: a
host test used 12.3 to 12.7 CPU s with the cache and 12.7 without, as the commit that added it
measured (748 CPU s for the host tests without, 756 with). It costs 26 slots of 25 s on every
change under be-host or an app, and puts a 64 s step on the critical path. Remove the genrules
and `BE3_CODE_CACHE`/`BE3_CODE_CACHE_READ_ONLY` from `apart_env`; the shipped host keeps
filling its own cache. Update the table in decisions/guests_run_on_v8.md. About 650 s, and a
minute of wall time.

### 3. Run tests on Liftoff alone

About 40% of a host test's CPU is V8 compiling wasm, and half of that is TurboFan optimizing
code in the background for a process that lives a few seconds. With `--liftoff-only`, the host
test measured went from 12.3 to 12.7 CPU s to 9.6 to 10.0 (and 1.7 GB to 1.45 GB resident);
`--no-wasm-tier-up` and `--wasm-lazy-validation` changed nothing. Add a way for a test to give
V8 flags (an environment variable that `initialize` in crates/be-wasm-host/src/engine.rs
appends, set by crates/be-host-tests' `run_env` and by be-sdk-test-runner), keeping shipped
builds as decisions/guests_run_on_v8.md says. About 540 s of host tests, and some of the app
tests' 309 s.

### 4. Move the web bundle and the HTML core to `--thorough`

Needs the user's decision: decisions/verify_compiles_one_configuration_per_target.md keeps
`:web-dist` in verify on purpose.

- `:web-dist` recompiles be-host and the 79 crates under it for `wasi` on every change beneath
  them: 680 s, with no test of it in verify.
- The HTML core's tests (beui's and beui-view's `html-test`, be-server-portal-ui's test, and the
  browser tests on `wasi_html`) recompile beui's component layers and the dock twice more: 430 s.

Both would be built by `./scripts/verify --thorough`, which `./scripts/deploy` should then run
first.

### 5. Compile type modules' own crate at opt-level 0

A type module's `:wasm` compiles its crate again at the workspace's wasm level, 1:
be-type-logic-grid's took 38.6 CPU s at 1 and 7.3 at 0. The host test measured was unchanged
with every type module at 0 (11.7 to 12.2 CPU s). Set `OPT_LEVELS["pure_guest"]`'s dev wasm
level to 0. About 275 s. (Everything at 0, the crates under the apps too, saved more compiling
but made the host test cost 16.7 CPU s, a third more, so the workspace's wasm level stays 1.)

### 6. Host tests: fewer starts, cheaper starts

The 211 host tests used 2,580 CPU s (median 11.7) while they drew through lavapipe under
be-root; painting without a GPU (guides/testing_a_gui.md, 6) took them to 1,780 (median 8.3),
and a test that only starts, shows the Files and closes from 6.4 to 4.0, so starting and
stopping is still about 850 s. In November there were 127 host tests at a median 2.5 CPU s.
Choices, for the user:

- Merge tests that share a setup into scenarios (guides/performance.md, Rules already asks
  this of new checks).
- Keep a core set in verify and make the rest thorough.
- Make the start cheaper. Of a start's CPU, V8 compiling functions lazily is about 20%,
  validating modules 8%, decoding and instantiating 10%, all for the same libraries in every
  test.

### 7. be-block-client's slowest test

`contents_read_together_match_what_each_block_saved` takes 36 of the crate's 163 CPU s for 19
small texts and one 8 MB image. Most of its profile is ChaCha20 decryption, far more than the
bytes it saves, and `syncfs` on every object a `FileStore` writes. Find what decrypts the same
data again; it is probably a cost the product pays too.

### 8. Type crates compiled twice for wasm

Each `be-type-*` crate compiles once as a library for the apps and again as `:wasm` with its
`module` feature: 288 s for the libraries in this run, beside their `:wasm`. After step 5 the
second compile is cheaper; making `:module` a thin crate over the library would remove it.

### 9. Experiments

- Pipelining off (`nightly_features`' metadata compiles): 670 s less work, a longer chain to
  be-host. Measure verify's wall time and critical path from `target/build-record.json`.
- Tests that sync a `FileStore` on a worker flush the dirty data of all 16 actions running
  there; a test-only switch could skip it. The cost is on the server's disk, not in any action's
  time, so measure it from the dashboard's disk pressure.
- Codegen units: 4 rather than 16 took 7% less CPU on a test module at opt-level 1.
- `-Zthreads=8` against 1 made no difference to the CPU of a type module's compile.

## The cache

One foundational edit writes 15.8 GB of new outputs (9.6 GB of it linked binaries: be-host's
test harness 672 MB, be-host 538 MB, be-host-stack's harness 506 MB, and so on), and NativeLink
copies every blob an action runs as an executable into `content.exec`, outside the 270 GB limit.
So the CAS holds at most about a dozen such verifies. Eviction is least recently used, and every
existence check refreshes a blob (`sizes_for_keys(.., peek = false)` in NativeLink 1.8.6's
filesystem store), as does the action cache's completeness check. A third-party crate compiled
for every Linux build stays; one built only for Android, Windows, macOS or release builds is
evicted within hours by test binaries.

- **Keep small blobs in a second tier** (servers/build/nativelink.json5). The worker needs a
  `fast_slow` CAS whose fast side is one filesystem store; its slow side can be a
  `size_partitioning` store sending blobs under 64 MiB to a second filesystem store and larger
  ones to `noop`. rlibs, metadata and modules then outlive the churn of large binaries,
  and `fast_slow` copies one back into the fast store when an action needs it. Writes go to both
  tiers, so split the disk: for example 150 GB fast, 150 GB slow, and room for `content.exec`
  and `/work/run`.
- **Keep third-party builds warm.** A daily `buck2 build -M none` of the third-party crates for
  every platform (on the build helper's host, whose checkout persists) costs only cache lookups
  and refreshes each crate's outputs and action result.
- **Write less.** The largest writes are the native test harnesses and be-host; every step
  above that builds less writes less too.

## How it was measured

- Execution time per action, cached or not, category and configuration: buck2's event log,
  `SpanEnd` events with `ActionExecution` data; the critical path with queue time:
  `target/build-record.json`; each test's CPU: the run-test line in its action's stderr.
- A test's CPU with other flags: build its `[command]` with `-M all` and run the launcher with
  the JSON's environment here, as be-tool-local's `stress` does.
- One rustc action's CPU here: append `compile_error!("x");` to the crate's source, build the
  target with `--materialize-failed-inputs`, take the failed action's digest from
  `./scripts/buck log what-ran --format json`, read its Command from the CAS through the relay
  (`BatchReadBlobs`), restore the source and run the command; the args file is in `buck-out`.
