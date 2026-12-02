# Files asynchronous to the guest

Depends on: plans/host_as_platform_adapter.md step 5b3.

Set aside until the user picks it up.

## Goal

A guest's file I/O as awaitable `be3:capabilities` calls on native and the web, as `net` and
`timers` are, so no guest thread ever blocks on storage: on the web, no files.js worker beside a
granted instance, no window its calls are copied through, and no `Atomics.wait`
(decisions/a_web_instances_capabilities_are_served_in_its_worker.md, where 5b3 serves them as
WASI instead).

## Who uses files

Only the block stack's instance takes the files grant (be-sdk-root's `stack.rs`, `STACK_FILES`),
and 5g leaves it the only one: its refs database (be-block-client's `refs/sqlite.rs`,
`be-refs.sqlite3`), its accounts (be-host-core's `accounts.sqlite3`), its object store
(be-block-store's `FileStore`) and the data directory's lock (be-host-stack's `lock_data_dir`).
No app is granted files.

## What blocks it

The stack's SQLite (refs and accounts, through rusqlite) calls its VFS synchronously, and a
single-threaded guest cannot wait on an awaitable call from inside one. The object store is not
the obstacle: `FileStore`'s `put` (a temporary file renamed into place), `get`, `has`, `len`,
`remove`, `hashes` and `sync` are whole-object calls the stack makes from its own tasks, so
`ObjectStore` could become async on the guest's executor (an awaitable `files` capability per
call) without SQLite. Blobs are objects in the same store. What stays synchronous is SQLite
alone, and the data directory's lock, which an instance-wide grant could stand in for.

## Options for SQLite

- **Replace SQLite in the stack**: refs and accounts kept in a store whose calls are async
  (records as objects in the object store, or a log the stack replays), losing SQLite's
  transactions and queries, which the refs database leans on.
- **Hold SQLite in memory with asynchronous write-back**: SQLite's `memdb` VFS (or
  `sqlite3_deserialize` of the file at open), with each committed transaction's pages written
  back through the async capability after it commits. A commit then is not durable when it
  returns: a crash or a closed tab loses what was committed since the last write-back, which a
  journal written ahead of acknowledging (the outbox, for one) has to allow for.
- **Asyncify**: SQLite has no asynchronous VFS of its own, and no build option makes it one
  without suspending the caller. Without JSPI, the only way is Binaryen's Asyncify transform
  over the whole guest (Rust and the C it links), as wa-sqlite's async builds do: the guest
  unwinds out of a VFS call and is rewound once it is answered. It roughly doubles the code
  that is transformed, slows every call through it, and has the host drive the unwinding,
  which no other guest needs.
- **A pool of handles opened ahead** (SQLite's own `opfs-sahpool` VFS, for comparison): its
  handles are opened asynchronously once, at start, and every call after is synchronous on
  them. That makes SQLite's calls synchronous without a helper worker, but still synchronous,
  so it does not meet the goal; it is what the web could do in the instance's worker instead of
  5b3's files worker if the copying ever costs too much.

Done: the stack's storage reaches its files only through awaitable calls on both platforms, the
files grant is a `be3:capabilities` interface with no WASI file calls behind it, and the web's
files.js window for guests is gone.
