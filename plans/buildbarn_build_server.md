# The build server on Buildbarn, with a storage service of our own

Depends on: none.

nl.be3.pfg.pw moves from NativeLink to Buildbarn's scheduler and worker, and then to a storage service of our
own in front of them whose eviction keeps what will be asked for again. The host name, Caddy, the token, the
tunnel and the build records stay as they are (guides/build_server.md); the cache starts empty, and its first
`./scripts/verify` takes about 30 minutes.

## Why

Speed, from the cache and from the queue:

- **The cache forgets what is still current.** Every Windows or release build, and every deploy, builds the
  third-party dependencies again, though they have not changed: agents build only Linux and verify, whose
  outputs are newer, so least-recently-used evicts the rest. Each commit's first-party outputs and test
  binaries, which nothing will ask for again once the next commit replaces them, fill the space instead.
- **A restart throws out useful cache.** NativeLink 1.8.6 keeps its LRU order only in memory. At startup it
  adds the files it finds in directory order (`add_files_to_cache`, `filesystem_store.rs`), which with names
  that are digests is random, and it reads each file's atime but uses it for nothing that orders eviction. Until
  each blob is touched again, what is evicted after a restart is chosen at random.
- **Half the disk is unused.** The CAS's limit counts only `cas/content`; the mode-0555 copies in
  `cas/content.exec` can grow as large again, so the limit is 270 GB of a 601 GB disk.
- **A verify holds up an agent's test.** NativeLink's scheduler runs the highest priority, then the oldest:
  an agent's `./scripts/test` waits behind every action a verify queued before it. Buildbarn's scheduler
  (`in_memory_build_queue.go`) is fair across invocations: each buck2 command sends its build id as
  `tool_invocation_id`, and a free slot goes to the invocation with the fewest actions running, weighed by
  priority.

## The design

- **Buildbarn's scheduler and worker run the actions.** `bb-scheduler` keeps the queue in memory, with one
  predeclared platform queue for the action image (`worker_properties()`, buck/tools/defs.bzl) and invocations
  keyed by `tool_invocation_id`. `bb-worker` builds each action's directory by hardlinking from a local file
  cache it fills from storage, and `bb-runner` runs the action inside the action image, sharing the build
  directory with the worker. 16 actions at once, one per vCPU, as now.
- **Priority flips sign.** REv2, and Buildbarn, run the lowest number first; NativeLink ran the highest. Between
  invocations Buildbarn weighs each step of priority by 2^0.01, so -1 against 0 would change nothing: CI sends
  1000 (`REMOTE_PRIORITY`, buck/platforms/profile.bzl; crates/be-tool-bootstrap's server.rs), which gives an
  agent's build about a thousand times CI's share of free slots, and everything else 0.
- **Storage is first bb-storage, then ours.** Both answer the CAS, the action cache, ByteStream and
  Capabilities, and pass Execute, WaitExecution and Operations on to the scheduler, so Caddy and the tunnel keep
  one upstream.
- **Our storage service evicts replaced outputs first.** Every action result names the Command that made it.
  Its slot is that Command with every hash in a `buck-out` path masked: the prelude's rust rules name outputs
  by content on a build server (`RUST_LOCAL`, profile.bzl), so paths alone change every time, while the
  arguments (target triple, opt level, cfgs, features) and environment keep configurations apart. buck2 sends
  no `target_id` to do this for us (its re_grpc client leaves it empty). Two results in one slot are two
  versions of one output, and eviction goes in tiers:
  1. versions of a slot older than its newest few (four, to start: one per live branch), least recently used
     first;
  2. blobs no result names (uploaded sources and toolchain archives), least recently used first;
  3. the newest versions of each slot, least recently used first, only when the rest is gone.

  So a commit's debug rlibs and test binaries go once the next commit replaces them, and a Windows build's
  dependencies, which nothing replaces until a version or toolchain moves, stay however long ago they were
  used. Every action result is kept while its outputs are, and a result whose outputs are gone answers
  NOT_FOUND, as bb-storage's completeness checking does.
- **A blob answered present stays a while.** A blob `FindMissingBlobs` reported present, or an `Execute`'s
  input, is not evicted for ten minutes, so the `Execute` that follows finds it. The next bullet's window
  replaces this lease once it lands.
- **What the server vouched for stays until buck2 stops believing it.** buck2 trusts a blob is on the server
  for a while after being told so, and sends an `Execute` naming it without asking again. The pinned release
  (2026-09-15) treats an action result's outputs as present for `cas_ttl_secs` (3 hours by default) and keeps
  `FindMissingBlobs`'s answers for 12 hours, a constant in its gRPC client; buck2's main branch ties that cache
  to `cas_ttl_secs` too, which `[buck2_re_client]` sets. So the server does not evict a blob it vouched for
  within that window: answered present by `FindMissingBlobs`, named by a result `GetActionResult` or `Execute`
  returned, read, or an `Execute`'s input. Then no client has to kill its daemon because of eviction. The
  window is 12 hours until buck2 moves past the release that fixes it, then `cas_ttl_secs`, set to an hour.
  When the disk is full of vouched blobs, the server evicts them anyway, oldest first, and counts it; the
  daemon kill (guides/build_server.md, When a build keeps failing) is what recovers that.
- **It survives a restart.** The index (blobs, slots and their versions, last use, results) is SQLite beside
  the blobs, and access times are written in batches. A crash loses at most the last batch's access times.

## Steps

1. **Buildbarn with bb-storage.** In `servers/build/default.nix`, NativeLink and `nativelink.json5` give way to
   `bb-storage`, `bb-scheduler`, `bb-worker`, and `bb-runner` in the action image (its binary copied in from
   `bb-runner-installer`), as containers pinned by digest like Prometheus's. Their configurations are Nix
   attribute sets written out with `builtins.toJSON`, which Buildbarn's Jsonnet reads as is. bb-storage's CAS
   and action cache are `local` stores on block-device files with `persistent` state, sized to the disk: about
   450 GB of CAS beside a 60 GB worker file cache, the swap file and the system, with the key-location map
   sized so `buildbarn_lossymap_hash_map_put_too_many_iterations_total` stays 0. Caddy and `nl-tunnel` point at
   bb-storage. `REMOTE_PRIORITY`'s CI value becomes 1000. The dashboard: Prometheus scrapes each component's
   metrics, `nl-otel` and `otel-collector.yaml` go, `build-server.json`'s queue, execution and store panels are
   rewritten for Buildbarn's metrics, and `nl-stats.py` keeps only the build records. guides/build_server.md,
   guides/servers.md, ci.yml's comment, the bootstrap's words for `custom` and re-relay's comments stop naming
   NativeLink. About 400 lines of Nix and configuration. Done when: a cold and a warm `./scripts/verify` pass
   (the warm one timed against 56 s); after restarting every unit a verify is all cached; and an agent's
   `./scripts/test` started during a cold verify starts running within a few actions' time.
2. **The storage service, a drop-in for bb-storage.** A crate, `crates/be-tool-re-storage`, run on the server
   in place of bb-storage, with plain LRU eviction at first. Rough sizes, in lines of Rust:

   | Part | Lines |
   |---|---|
   | REv2, ByteStream, longrunning and rpc protos (vendored) and their generated tonic code; main, config | 250 |
   | CAS (`FindMissingBlobs`, `BatchUpdateBlobs`, `BatchReadBlobs`, `GetTree`) and ByteStream (resumable writes, chunked reads, digests checked on write) | 600 |
   | Action cache, with completeness checked through output directories' trees | 300 |
   | Capabilities, and Execute, WaitExecution and Operations passed on to bb-scheduler | 250 |
   | Blobs on disk: sharded files, written to a temporary file and renamed, size accounting, recovery at startup | 400 |
   | SQLite index: blobs, results, batched access times; the leases on blobs answered present | 500 |
   | Eviction: watermarks, a background evictor, LRU over the index | 250 |
   | Prometheus metrics: bytes and evictions, results missed because their outputs were evicted | 150 |
   | **Total** | **about 2,700**, and about 1,500 of tests |

   tonic and prost join `[workspace.dependencies]`; codegen runs in a build script with a `protoc` pinned in
   third-party/dependencies.json, unless checking the generated code in is simpler under buck2. buck2 builds the
   binary like be-server's, and it is deployed as be-server is (`./scripts/deploy`'s copy and a unit run through
   `programs.nix-ld`); while the build server is the thing that is broken, it is built with
   `BE3_BUILD_SERVER=local` (guides/running/local_buck2.md). Tests start the service in-process and drive it with
   a tonic client: each call, a restart keeping every blob and result, and an evicted input answering an
   `Execute` FAILED_PRECONDITION with a `PreconditionFailure` naming it MISSING, as re-relay expects
   (`cas_test.go`). Done when: the server runs on it, and a cold and a warm verify pass and take no longer than
   on bb-storage. Depends on: step 1.
3. **Evict replaced outputs first.** Slots from each result's Command (masking hashes in paths, about 200
   lines), versions per slot, and the tiers above (about 300 lines more in eviction), with tests of the policy
   on recorded Commands. Before relying on the slots, record the Commands of a verify on two commits and of a
   Windows build, and check that each rlib and test binary lands in one slot across the commits and that no
   Linux and Windows action share one; where they do, add what tells them apart to the slot. Done when: the
   metrics show bytes per tier; and after a week of agents' verifies, a Windows build of be-host and a deploy
   run their third-party actions from cache (the build records' `cached` count). Depends on: step 2.
4. **Keep what was vouched for.** The index records when each blob was last vouched for, and eviction skips
   blobs inside the window (about 150 lines, with tests that an evicting store never drops a blob named in a
   result it returned within the window). When buck2 is next moved, if the release has the cache tied to
   `cas_ttl_secs`, the bootstrap writes `cas_ttl_secs = 3600` beside the server's addresses and the window
   becomes an hour. The metrics show the bytes held only by the window and the vouched blobs evicted because
   the disk was full. Done when: a week of normal use evicts no vouched blob, and `forgot` lines in
   `target/re-relay.log` come only from a full disk. Depends on: step 2.
5. **Run a dropped output's action again, only if step 4 is not enough.** That is, if the window holds more than
   the disk can spare, or dropping intermediates whose consumers' outputs are kept (v8's object files) is
   wanted. The server records the action that produced each output, keeps every result's Action, Command and
   Directory blobs, and when an `Execute`'s input, a read, or a result it is about to return names a dropped
   blob, it runs the producer again through the scheduler first, recursively, in the asking build's invocation
   and at its priority. A producer whose output comes out with a different digest cannot stand in, so the
   server drops the results that named it and the client recovers as it does today; the metrics count these.
   About 1,250 lines (lineage 200, checking input trees with a cache per Directory 250, running producers and
   joining runs already under way 350, the hooks in Execute, reads and the action cache 200, eviction of
   blobs that can be made again 150, digests that differ 100) and about 800 of tests against a fake scheduler
   whose actions are deterministic. Depends on: step 4.
6. **The decision.** decisions/build_server_is_buildbarn_with_our_storage.md: what was chosen and why, and what
   was rejected: NativeLink (no fairness, LRU order lost at restart, half the disk); bb-storage's own eviction
   (oldest block first, blind to whether an output was replaced); a server wholly our own (the scheduler,
   worker and sandbox gain nothing from being ours); a separate cache pool for Windows and release builds
   (buck2's instance name is per daemon, and the replaced-first policy makes it unnecessary); and, if step 5
   was not needed, running a dropped output's action again on the server (the window does the same for
   less). Depends on: step 4.
