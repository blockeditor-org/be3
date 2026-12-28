# Simpler code

Depends on: none at the plan level; see each step.

The user agreed to these on a survey of the code, preferring what removes the most lines or makes
a public interface simpler. Each step moves its callers in the same branch, keeps no old name,
alias or re-export, and changes no behaviour. The parts of the survey that change what the app
protocol says are steps of projects/be3/plans/a_smaller_app_protocol.md; bars are step 2 of
projects/be3/plans/a_shared_layout_tree.md.

The line counts are estimates made by reading.

## Steps

### 1. One id type, one type for each thing

At the end an app sees one type for a block, a query, a history, a search result, and every id is
`uuid::Uuid`:

```rust
let block: BlockInfo = graph.info(id)?;   // the type the protocol carries
if block.parent == Some(BlockParent::Block(folder)) { host.open_block(block.id, block.block_type); }
```

What goes:

- be-wasm-ops' `ids::Uuid` (`[u8; 16]`). The aliases (`BlockId`, `AccountId`, ...) name
  `uuid::Uuid`, which be-wasm-schema already encodes in the same 16 bytes, and the conversions at
  each side of the protocol go. be-block-keys signs and hashes bytes and keeps its arrays.
- be-sdk's twins of be-sdk-api's types, with their `encode`, `decode` and `From`: `BlockInfo`,
  `BlockQuery`, `BlockSize`, `BlockHistory`, `BlockMember`, `ArtifactState`, `StoredHead`,
  `SearchHit`, `SearchResults`, `OpenRequest`, `ShowRequest`, `HistoryRequest`, `FocusedBlock`.
  `BlockLocation` and `BlockParent` become one too.
  What be-sdk's have that the protocol's lack (names, labels, reach) moves with the type or
  onto what it is about.

About 1,000 lines. Depends on: none. Never in parallel with a step that rewrites be-sdk-api.

### 2. One object an app talks to

Today `EditorHost`, `EditorCore` (be-sdk), `Editor` and `Blocks` (be-sdk-beui) overlap.
`EditorHost` has 231 public functions. Of these, 3 have no caller, 11 have only tests, about 50 are called
only inside be-sdk, and 25 are queues to drain (`take_...`) beside a signal that says the same.

At the end an app has one `Editor`. What it may ask is a method, and what it may read is a
`Live<T>`: the value now, and a callback when it changes. An app without beui uses it as it is, and
be-sdk-beui adds only what beui needs: reading a `Live<T>` as a signal, its frame, its dock.

```rust
// without beui
let history = editor.history();
let _held = history.on_change(redraw);
if history.get().can_undo { editor.undo(); }

// with beui
let can_undo = editor.history().signal().map(|history| history.can_undo);
```

- One way to read a thing: no `watch_x`, `x` and `take_x` for one subject. What is an event
  and not a state (a drop, a picked menu item) is a callback, not a queue.
- One way to ask a thing: `open_block`, `open_block_with`, `open_block_via` and `open_block_at` become
  one call that takes the protocol's `OpenRequest`; `block_content`, `content_of` and
  `related_content` become one.
- What only be-sdk, the host or a test calls is not public to apps.

Done when be-app-example-triangle, which has no beui, and be-app-file-tree, which asks the most,
both read as above, and no app names `EditorHost`, `EditorCore` or `Blocks`.

1,000 to 1,500 lines. Depends on: step 1.

### 7. be-host-stack: one way from a call to the store

A call from the core or an editor goes through a public function (177 of them, many only wrapping a
command), one of about 75 `Command`s, and the worker's match that unpacks it and calls a function of the same name.

At the end the caller holds the stack, and a call is one function that runs in the worker, beside what it
changes. What must be answered later returns a future rather than taking a reply. What the reader sees
at once stays apart from what the worker keeps, as now.

1,000 to 1,500 lines; nothing changes for an app. Depends on: the storage steps of
projects/be3/plans/freezing_block_types.md, which rewrite the same files.

### 8. be-host-stack: one way to run

The app runs the stack only as a guest. `native.rs` runs it on a thread of its own, with a lock and a
`Condvar` that a guest never waits on, for the tests alone. About 60 lines ask which it is.

At the end the worker runs on its caller's executor everywhere, natively too, and nothing in the crate blocks.
A test drives it until what it waits for is there.

1,000 to 2,000 lines, but some 400 test files lean on the waits. Depends on: step 7.
