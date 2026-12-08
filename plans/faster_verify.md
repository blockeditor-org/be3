# A faster `./scripts/verify` after an edit to a foundational crate

Depends on: none.

A one-line public addition to `be-wasm-schema` (beneath 156 Linux and 151 `wasi_guest` crates)
took `./scripts/verify` 14 min 40 s on an otherwise idle build server in December 2026; the same
verify fully cached took 60 s. The build is CPU-bound: of the 875 s critical path, 600 s were
actions waiting for one of the worker's 16 slots, so wall time follows total work, about
`execution seconds / 16`.

The goal is 210 s for that edit on the same server, with no more capacity: about 3,000 execution
seconds. Steps 1 to 5 and 7 landed in December 2026 (guides/performance.md, What it cost in
December 2026, has the breakdown that chose them), and host tests paint without a GPU. A verify
that rebuilt the wasm side and be-host then took 555 s for 5,921 execution s, the host tests
1,602 CPU s of it. What is left, by payoff:

## Steps

### 6. Host tests: share be-host's starts, then a core set

The 211 host tests use about 1,600 CPU s (median 7.3 s); a test that only starts, shows the
Files and closes uses 4.0, so starting and stopping is still about half. In November there were
127 at a median 2.5 CPU s. First make several tests share one start (grouped by the apps they
stage, or a reset between tests in one host); then the user chooses which tests move to
`--thorough` so that the host tests in verify come to a few hundred seconds.

`on_a_phone_the_files_show_what_the_device_keeps_after_its_connection_drops` uses 30 to 42 CPU s
and fails about one run in two: offline, the host is busy loading the organization's graph for
the whole wait. Fix the loop.

### No test waits out a real-time limit

be-host-stack's `FLUSH_TIMEOUT` (5 s) is measured with `Instant`, so a test that silences the
server and then flushes or stops waits it out; measure it, and the link's `PONG_WAIT`, on the
stack's clock so tests advance it. Tests idle for long in be-host-stack:
`an_edit_counts_as_unsaved_until_the_device_keeps_it_though_the_server_does_not_answer` (20 s
for 0.2 CPU s) and `in_a_guest::tests::the_stacks_instance_finds_blocks_for_quick_open` (10 s
for 0.9). An idle test still holds a worker slot.

### 8. Type crates compiled twice for wasm

Each `be-type-*` crate compiles once as a library for the apps and again as `:wasm` with its
`module` feature: 288 s for the libraries in this run, beside their `:wasm`. After step 5 the
second compile is cheaper; making `:module` a thin crate over the library would remove it.

### Not worth doing now

- Running `run_apart` parts several to a process: a part's start costs about 0.01 s of its 0.4
  (be-host-stack, measured December 2026).
- Linking app test modules against the app's library (decisions/app_tests_compile_with_their_app.md):
  after step 1 the 32 test modules cost 330 execution s, so it would save 150 to 200 s for the
  `pub` items and white-box tests it costs. Reopen with the lint that decision names if the goal
  is still short.

### 9. Experiments

- Pipelining off (`nightly_features`' metadata compiles): 670 s less work, a longer chain to
  be-host. Measure verify's wall time and critical path from `target/build-record.json`.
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
