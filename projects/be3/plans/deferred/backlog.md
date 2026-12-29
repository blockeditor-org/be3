# Backlog: set aside

Depends on: none.

Items set aside until the user picks them up.

## Block size

- **A text block's reported size grows fast.** long1.md, about 30 KB of Markdown, showed as
  "Text · 31 KB" in the files list after import and "Text · 154 KB" after a handful of short
  edits and a few restarts; tiny.md, with about 21 KB pasted in, showed 22 KB. Likely revision
  history counted in the size, or kept more than it needs to be.

## beui scrolling

- **First scroll is short on Linux.** The first wheel event scrolls less than
  every later one. No reproduction yet, and a headless machine has no real
  wheel: it needs the backend (winit, DRM and libinput, or the web) and an
  input sequence to replay before it can be fixed.

- **be-host's overflow check flags a child slid or scrolled by its parent.** be-host clips
  each child view to the clip window its parent reports (`compositor/editors.rs`), and cannot
  see a translation or scroll inside the parent app's document, so a host painting of a back
  swipe or a half-scrolled child fails as "cut off by a clip nothing scrolls". Let the parent
  report that the child's window moves with its content, and exempt it as a pannable canvas is.
  This was be-host's own UI's check, deleted with it:
  under the root no one checks the clips it places children in (be-root's `paintings` reports no
  overflows of its own). If the root gains that check, this applies to it.

## Loading part of a document

Documents save as parts chosen by their structure but still load whole
(projects/be3/guides/blocks/content_types.md, "The stored form"). Let the model load part
of one: an attribute such as `#[model(lazy)]` on a `List` whose parts' objects
load when first read, through the `read-part` path a `Loads::FirstPart` type
already uses. Saving hands an unloaded part back as `Reused`, which keeps its
node's own references (`Part::Node { references }`,
`be-block-model/src/parts.rs`), so such a document drops only the unloaded
parts' references from `references_in`. Done when: a document with a lazy list opens
without reading that list's parts, and saving it reuses them with their
references. Until this lands, documents merge as whole bytes (`merge3`), not by parts
(projects/be3/guides/type_modules.md, "Merging by parts").

Set aside by the owner.

## The search index's commits

- **Each version of a long text has all of it indexed again.** While someone types, each version
  saved has the stack read the block's whole text (up to `MAX_TEXT`), split and fold every word, and
  write and seal a segment holding all its terms, so one letter in 1 MB of Rust costs about 16 to
  20 ms, in steps of about 4 ms. An index by changed pieces needs the text's documents to be
  pieces that stay where they are as the text around them changes (as the text's stored parts do),
  each keyed by its content, positions counted within a piece, and a search for words side by side
  that looks across the edge of two. It needs `search-text` to answer which pieces changed since the
  head the index holds, and the entry below, or every piece's entry is written again. Done when: a
  letter in 1 MB of text indexes a number of bytes that does not grow with the text, held by a test.
- **Each commit lists every object of the index again.** A publish writes a `commit_objects` row
  for every object of its commit and deletes those of the commit it replaces in its retention slot
  (`thin_history`), whatever it changed. For an index of 457 objects in an organization of 2,000
  blocks that is about 4.5 ms of a publish's 20 ms, and at 20,000 blocks 7 of 27 (release build,
  December 2026), where writing four rows takes 0.2 ms. It needs a commit to take over the rows of
  the one it replaces, so the retention planned before anything is written, and rows keyed by
  something both commits name. Parked until measured to hurt. Done when: a publish writes only what
  differs between its commit and the ones it adds to and replaces, with a test that bounds the
  rows written per publish by what the publish changed.
- **An edit of one row writes an entry for every row.** A table entry holds the newest commit its
  document was seen at, so with each edit of a database all its documents are put again, though the
  text of only the changed ones is indexed: with 10,001 rows about 50 ms on the stack's thread, with
  the whole table read, sealed and sent. The rows cannot just be left out: a merge keeps the entry of
  the newest commit per document (`Index::merge`), so a lagging device's older entry or removal of a
  row that was changed and changed back would win over the unchanged one. The index has to hold the
  commit each block was seen at once, and an entry only the commit its text came from; `apply` then
  writes the entries whose text or source changed and the removals, and a merge takes a block's
  entries from the side that saw the later commit of it. A log's documents (`log_puts`) are put
  one by one as of their own arrival and stay compared one by one. It changes the index's format,
  which is not to be frozen (projects/be3/plans/freezing_block_types.md: an index is made again), so
  it can come at any time. Done when: an edit of one row writes a number of entries that does not
  grow with the rows, and a merge with a device that lags keeps the newer block's rows, a row changed
  and changed back and a row removed and undone among them, with tests.

## Whole-content replacements

- **A replacement that keeps undo.** A whole-content `Replace` (`FromEditor::Replace`: a
  revision restore, an import over a block) clears the replica's undo history
  (be-sdk-type-guest's `clear_history`), since it reloads. For a document it could instead go
  through `Document::changes_to`, applying what differs as one ordinary step that undo
  reverts and that leaves others' edits alone. Done when a replacement's lost undo is felt.

## Map values with fields of their own

- **A `Map` whose values are objects.** A `be_block_model::Map` value is a whole serialized
  value: a write puts the entry whole (`Change::Put`), in sync as in `changes_to`, so one
  field written while another device or an earlier write changed a different field of the
  same entry loses that one. `DisplaySettings` and `InputSettings` keep each of a screen's and
  a pointer's settings in a map of its own instead.
  The general fix is a map whose values are objects, each field merged and diffed apart, as a
  `List`'s items are. Deferred: it changes the model's tree (objects keyed by a map key rather
  than an id), its sync and `changes_to` together, while no other type writes a map entry field
  by field (`BoatSettings`' keys and terminals are written whole). Done when a type needs
  per-field merging of map values a map apiece does not suit (fields added at run time, or
  many of them).

## Reconnecting on Android

- **Why a reconnect hits "the session has a newer owner"** is still not known:
  a test's drop and reconnect did not meet it. The error no longer outlives its
  cause: it clears once the device is connected with nothing waiting (`report`
  in be-host-stack's worker.rs). Set aside: not reproduced, and the error now clears.

## Apps

- **An app isolating its children.** Under a root, one app runs every child of its staged app
  (be-sdk-root's `Pool`), so one crash fails them all, which is expected
  for now. An app may later isolate its editors by spawning more wasm processes of its own.

## Build

- **SetStackLimit through a mangled name.** be-wasm-host calls V8's `v8::Isolate::SetStackLimit`
  by its C++ symbol (`engine::set_stack_limit`), which the v8 crate does not bind. Drop it once
  rusty_v8 binds it, or a C++ shim compiled against the crate's `v8/include` lands with a C++
  toolchain for every platform. A v8 bump that renames it fails at link time.

- **Build dependencies share their features with the build.** buckify unifies features per
  platform without keeping a build script's dependencies apart, so the native host's naga carries
  `wgsl-out` and regex-automata carries `dfa` because vello_gpu_shaders' build script asks for
  them.

## Local accounts

- **A server for a local account.** Done when: a local account can be given a
  server, sending everything it holds there as a push to a new remote, and goes
  on as that server's account.

## beui platforms: needs a Mac

- **A live resize on macOS.** `CAMetalLayer`'s default `contentsGravity` (resize) may stretch
  the last frame while a window is resized live, before beui draws the new size. Check it, and
  set it to top left if so, as X11 keeps the last frame at the corner (beui-platform-winit's
  `backdrop.rs`). Done when a live resize on a Mac shows the last frame unstretched.
  Checked: wgpu 30 makes its layer through raw-window-metal 1.1, a sublayer that leaves
  `contentsGravity` at `kCAGravityResize` (its `observer.rs`), so it does stretch. Setting
  `kCAGravityTopLeft` on it, as `Surface::as_hal::<Metal>` gives its `render_layer()`, after each
  `create_surface` (beui-renderer-wgpu `window.rs`, `present.rs`), is the likely fix.
  The fix is in, untested on a Mac: `keep_last_frame_at_corner` (`present.rs`) sets it in
  `Target::attach`, which every window surface goes through (`window.rs`' attach, and the one
  `Gpu::reopen` returns). It type-checks for macOS
  (`./scripts/buck build //projects/be3/crates/beui-renderer-wgpu --target-platforms
  root//projects/monorepo/buck/platforms:macos_arm64`) but nothing here runs it. On a Mac, check that a live
  resize keeps the last frame at the window's corner, unstretched, with the new part showing
  the clear colour until beui draws it, and that the window still shows after a device loss
  and after moving to another display (each makes a surface again).

## Component macro: needs rustc

- **Internal trait names left in a slot's error notes.** A children slot asks its
  type for the shape's trait directly, so `ChildShape` and `TakesChildren` no longer
  show in rustc's "required for ..." notes. Two hops still do: an `Option` slot's
  `TakesOptionalBlock` (`a_frame_takes_one_child`), and the `Exact<P>` or
  `ExactWithin<P>` wrapper of a slot whose type comes from what is passed
  (`a_loading_hands_its_content_no_value`), both in projects/be3/compile_fail/beui and pinned
  there with `//~ NOTE`. Done when: those notes name only the declared prop type and the
  slot's own trait, or are suppressed, shown by the pins; left until rustc can hide
  a blanket impl's note while keeping the leaf trait's `on_unimplemented` headline.

## Windows desktop picking: needs Windows

Left from the Windows `--desktop` picker (projects/be3/crates/be-host-win32, projects/be3/guides/desktop/windows.md); none of it has run on real Windows yet:
- Losing the foreground to an unpicked window is seen only at the next 1 s tick: a system-wide hook on EVENT_SYSTEM_FOREGROUND alone, whose callback compares the window with the known handles and reads nothing else, would make it immediate.
- A launched program's window created before its process hook lands is missed until its next event: on a launch, seed its threads from CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD) filtered to the pid (needs the windows crate's ToolHelp feature).
- A Store app's window belongs to ApplicationFrameHost.exe, so its launch shows nothing: say so, or open the picker, when a launch shows nothing within a few seconds or its process exits.
- The system-wide EVENT_OBJECT_LOCATIONCHANGE hook (for the cursor) hears every caret, progress bar and window move in the system: hold it only while the cursor is over a shown window, or read the cursor on a frame tick.
- Picks are not remembered across restarts; placeholders offer "Pick its window" instead.

## Recordings of bug reports

- **Workers and type modules are not recorded.** Only the root and the apps are
  (projects/be3/guides/apps/runtime.md, Recording a guest). Done when: a report that needs one has
  it: the same recorder can take them.
