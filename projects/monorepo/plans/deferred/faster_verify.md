# A faster `./scripts/verify` after an edit to a foundational crate

Depends on: none.

A one-line public addition to `be-wasm-schema` (beneath 156 Linux and 151 `wasi_guest` crates)
took `./scripts/verify` 14 min 40 s on an otherwise idle build server in December 2026; the same
verify fully cached took 60 s. The build is CPU-bound: of the 875 s critical path, 600 s were
actions waiting for one of the worker's 16 slots, so wall time follows total work, about
`execution seconds / 16`.

The goal is 210 s for that edit on the same server, with no more capacity: about 3,000 execution
seconds. Steps 1 to 5 and 7 landed in December 2026 (projects/be3/guides/performance.md, What it cost in
December 2026, has the breakdown that chose them), and host tests paint without a GPU. A verify
that rebuilt the wasm side and be-host then took 555 s for 5,921 execution s, the host tests
1,602 CPU s of it; sharing starts then took them to 1,003. The edit to be-wasm-schema then took
587 s for 6,152 execution s: rustc 2,700 (linking test harnesses and programs 914, rlibs 860,
wasm cdylibs 416, metadata 379), painting tests 2,996, other tests 383. What is left, by payoff:

## Steps

### 6. Host tests: share be-host's starts, then a core set

The 211 host tests used 2,580 CPU s (median 11.7) while they drew through lavapipe under
be-root; painting without a GPU (projects/be3/guides/testing_a_gui.md, 6) took them to about 1,500 (median
6.3), and running them in groups that share one be-host (projects/be3/guides/testing_a_gui.md, Shared
starts) to 1,003 in December 2026. At the end of that month they were 466 tests at 2,201; 12
that others show too were dropped and 31 made thorough, which left 423 at about 2,020. In November there were 127 host tests at a median 2.5 CPU s.
What is left, for the user:

- Merge tests that share a setup into scenarios (projects/be3/guides/performance.md, Rules already asks
  this of new checks).
- Keep a core set in verify and make the rest thorough.
- Larger groups: each group pays one start alone (about 2.5 CPU s more than a shared one), so
  the 43 groups of at most 8 could save about 40 s more as the 27 sets of apps, at the cost of
  longer actions and larger reruns when one fails or a painting changes. Twelve sets have one
  test each and share nothing.
- A cheaper session. In a session of a shared host, instantiating the apps against their
  libraries is about 8% of the CPU (`ProcessImports`, `ProcessExports` and import wrappers,
  for every export of every library), the block stack's worker 7%, and the apps' own work and
  the root's most of the rest.

### Not worth doing now

- Running `run_apart` parts several to a process: a part's start costs about 0.01 s of its 0.4
  (be-host-stack, measured December 2026).
- Linking app test modules against the app's library (projects/be3/decisions/app_tests_compile_with_their_app.md):
  after step 1 the 32 test modules cost 330 execution s, so it would save 150 to 200 s for the
  `pub` items and white-box tests it costs. Reopen with the lint that decision names if the goal
  is still short.

- Forge as rustc's codegen backend (projects/be3/decisions/rustc_codegens_with_llvm_not_forge.md): it
  would save 700 to 1,000 execution s, but it miscompiled be-block-model for wasm.

### 9. Experiments

- Pipelining off (`nightly_features`' metadata compiles): 670 s less work, a longer chain to
  be-host. Measure verify's wall time and critical path from `target/build-record.json`.
- Codegen units: 4 rather than 16 took 7% less CPU on a test module at opt-level 1.

## The cache

One foundational edit writes 15.8 GB of new outputs (9.6 GB of it linked binaries: be-host's
test harness 672 MB, be-host 538 MB, be-host-stack's harness 506 MB, and so on), and NativeLink
copies every blob an action runs as an executable into `content.exec`, outside the 270 GB limit.
So the CAS holds at most about a dozen such verifies. Eviction is least recently used, and every
existence check refreshes a blob (`sizes_for_keys(.., peek = false)` in NativeLink 1.8.6's
filesystem store), as does the action cache's completeness check. A third-party crate compiled
for every Linux build stays; one built only for Android, Windows, macOS or release builds is
evicted within hours by test binaries.

- **Keep small blobs in a second tier** (projects/monorepo/servers/build/nativelink.json5). The worker needs a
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
