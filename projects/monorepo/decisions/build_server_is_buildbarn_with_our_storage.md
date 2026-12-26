# The build server is Buildbarn's scheduler and worker behind a storage service of our own

nl.be3.pfg.pw runs bb-scheduler, bb-worker and bb-runner from Buildbarn's October 2026 releases, behind
re-storage (projects/monorepo/crates/be-tool-re-storage). re-storage is the CAS, the action cache, ByteStream and Capabilities, and it
passes Execute and WaitExecution on to the scheduler with buck2's RequestMetadata (projects/monorepo/guides/build_server.md).

## Why

- **Fairness between builds.** bb-scheduler shares the worker out by each buck2 command's `tool_invocation_id`, so
  an agent's verify runs beside a long CI build rather than behind it, and CI's priority puts it last. NativeLink
  ran actions in the order they came.
- **Eviction that keeps what will be asked for again.** re-storage evicts in three tiers: first versions of an
  output that newer ones replaced, then blobs no action result names, and current versions only when nothing else
  is left. A slot is the action's Command, with the `@` files it names, and with the content hashes in its
  `buck-out` paths masked. Each commit's rlibs and
  test binaries go once the next commit replaces them. A Windows or release build's third-party outputs, which
  nothing replaces, stay however long ago they were last used. NativeLink and bb-storage evict by age alone, so
  agents' Linux verifies pushed those outputs out.
- **No client is told a blob is held and then finds it gone.** buck2 trusts for hours that a blob is on the
  server once it has been told so: 12 hours for FindMissingBlobs' answers in the release pinned then; from buck2
  2026-11-01 it is `cas_ttl_secs`, set to an hour in .buckconfig, and the window is 90 minutes. re-storage does
  not evict a blob used within that window unless nothing older is left, and it counts the times it had to.
  Dropping such a blob is what made a daemon fail with `Record not found` until it was killed.
- **It keeps its order across a restart.** The index, with each blob's last use, its tier and each result's
  slot, is kept in SQLite beside the blobs. NativeLink forgot its LRU order when it restarted.
- **A small service of our own.** The scheduler, the worker and the sandbox gain nothing from being ours; storage
  is where the policy is. re-storage is about 2,300 lines of Rust and 500 of tests, besides the generated protobuf code.

## Rejected

- **NativeLink**, which ran before: it has no fairness between builds, its LRU order was lost on restart, and
  with its eviction settings it left half the disk unused.
- **bb-storage's own eviction**: it drops the oldest block whole and keeps only what was read since. It cannot
  tell a replaced output from one nothing replaces, and it can drop a blob it answered present a second earlier.
- **A remote execution server wholly our own**: the scheduler, the worker and running actions in their image are
  solved problems, and Buildbarn's handle them.
- **A separate cache for Windows and release builds**: buck2's instance name is per daemon, not per action, and
  evicting replaced versions first keeps those builds' outputs anyway.
- **Running a dropped output's action again on the server** (projects/monorepo/plans/buildbarn_build_server.md, the step left if
  the window is not enough): the window keeps what clients believe held for much less code. That step stays open
  until a week of use shows whether the window holds.
- **Buildbarn releases after October 2026**: their CAS stores blobs as chunks, which re-storage does not
  implement. The images stay pinned to the releases before that change.
