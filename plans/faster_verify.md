# A faster `./scripts/verify` after an edit to a foundational crate

Depends on: none.

A one-line public addition to `be-wasm-schema` (beneath 156 Linux and 151 `wasi_guest` crates)
took `./scripts/verify` 14 min 40 s on an otherwise idle build server in December 2026; the same
verify fully cached took 60 s. The build is CPU-bound: of the 875 s critical path, 600 s were
actions waiting for one of the worker's 16 slots, so wall time follows total work, about
`execution seconds / 16`.

Steps 1 to 5 landed in December 2026 (guides/performance.md, What it cost in December 2026,
has the breakdown that chose them). What is left, by payoff:

## Steps

### 6. Host tests: fewer starts, cheaper starts

The 211 host tests used 2,580 CPU s (median 11.7). A test that only starts, shows the Files and
closes uses 5.4, so starting and stopping is about 1,140 s of it; with be-root as the default UI
(December 2026) most tests draw through lavapipe, about a tenth of a test's CPU. In November
there were 127 host tests at a median 2.5 CPU s. Choices, for the user:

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
