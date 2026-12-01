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

## Loading part of a document

Documents save as parts chosen by their structure but still load whole
(guides/blocks/content_types.md, "The stored form"). Let the model load part
of one: an attribute such as `#[model(lazy)]` on a `List` whose parts' objects
load when first read, through the `read-part` path a `Loads::FirstPart` type
already uses. Saving hands an unloaded part back as `Reused`, which keeps its
node's own references (`Part::Node { references }`,
`be-block-model/src/parts.rs`), so such a document drops only the unloaded
parts' references from `references_in`. Done: a document with a lazy list opens
without reading that list's parts, and saving it reuses them with their
references. Until this lands, documents merge as whole bytes (`merge3`), not by parts
(guides/type_modules.md, "Merging by parts").

Set aside by the owner.

## Reconnecting on Android

- **Why a reconnect hits "the session has a newer owner"** is still not known:
  a test's drop and reconnect did not meet it. The error no longer outlives its
  cause: it clears once the device is connected with nothing waiting (`report`
  in be-host-stack's worker.rs). Set aside: not reproduced, and the error now clears.

## Apps

- **An app isolating its children.** Under a root, one app runs every child of its staged app
  (plans/host_as_platform_adapter.md, 4g7b3e), so one crash fails them all, which is expected
  for now. An app may later isolate its editors by spawning more wasm processes of its own.

## Build

- **Build dependencies share their features with the build.** buckify unifies features per
  platform without keeping a build script's dependencies apart, so the native host's naga carries
  `wgsl-out` and regex-automata carries `dfa` because vello_gpu_shaders' build script asks for
  them.

## Local accounts

- **A server for a local account.** Done: a local account can be given a
  server, sending everything it holds there as a push to a new remote, and goes
  on as that server's account.
