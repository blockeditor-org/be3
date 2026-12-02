# Thumbnails: cached block previews, and the file tree's grid

Depends on: none. (It builds on the root's children, plans/host_as_platform_adapter.md 4g7,
which every host test already runs.)

The files pane's Large icons grid shows each block as a picture of its content, made by the
same preview mechanism a presentation's filmstrip uses, and kept as a block so a folder looked
at again spawns no app and reads no content. Where there is no picture yet, the tile shows what
it shows today (the thumbhash, else the icon) until one is made.

## What exists

- **Previews.** A placer asks for a block's picture with `<ChildBlock mode=ChildMode::Preview>`.
  Under be-host's own UI the host runs the block's editor once (`editors.ensure`), paints its
  `ViewId::PREVIEW` offscreen and offers that texture to the placer's app
  (`be-host-runtime/src/previews.rs`, `backend.offer`); the placer hears
  `ChildPreview::Image(PreviewImage)` and be-sdk-beui draws it with beui (`preview::picture`).
  That is the picture the user asks for. Under a root (be-sdk-root's `Children`, what every host
  test runs) each preview place instead opens a live editor of its own and composites its screen
  in a hole (`ChildPreview::Composited`), so there a preview is an embedded subeditor, not a
  picture. Step 1 migrates it.
- **Block references in metadata** are real references of the block, as content's are (the user
  asked for this; the review confirmed it holds): they are tracked in the graph, the refs database
  and the server, so reachability, sharing, `be sync` and export see them: a defined value
  holding a `BlockRef` is published with the block, counts for backrefs and `KnowExists`, and holds its target without
  making it a child an app sees (`SETTINGS`, `SEARCH_INDEX`, the edit kinds). Artifacts already
  name their source with one (`ARTIFACT.source`). Nothing needs adding to metadata itself.
- **The search index** is the precedent for a block a block holds: a fixed type under it, named
  by a metadata key, with exactly its parent's access (`BlockNode::is_search_index`), refused
  grants, moves and ownership offers by the server, kept to few old states (be-server's
  `retention`), written offline-first through the outbox.

## The design

### The reference and the block

- `be_block_content::THUMBNAIL: MetaKey<BlockRef>`, a defined key on the source naming its
  thumbnail block. Defined once per block's life, when its first thumbnail is written; later
  renders replace the thumbnail's content and never touch the source, so they add nothing to the
  source's history and need no seal of its open session.
- `be_block_graph::THUMBNAIL_TYPE`, a block whose parent is the block it shows. Deleting,
  trashing or restoring the source takes it along as any child; it is held by the metadata
  reference, so it is never unfiled and never listed.
- Its content is a `Blob<ThumbnailKind>`: the payload is the encoded picture (PNG, which every
  platform already decodes through the `image`/`png` crates; at most 384 px on its long side,
  at the preview's aspect, so a hi-dpi Large icons tile at 76 pt and a filmstrip slide are both
  covered), and the header is `ThumbnailHeader { source, nested, width, height, app }`:
  - `source`: the hash of the source commit's manifest root (`Manifest::root`), the content
    alone, so a rename, a define (the `THUMBNAIL` define itself included) or a settings change
    never makes it stale;
  - `nested`: each block whose own preview the render drew inside it (a canvas's images), with
    that block's manifest root then;
  - `app`: the manifest id of the editor that drew it, so a block opened with another editor by
    default is drawn again.
- A blob replica loads only the header (`Loads::FirstPart`); the host reads the payload by range
  only to show it.

### Stale, and drawn again

A thumbnail is current when its `source` is the source's manifest root at the head the mirror
knows, every `nested` entry still matches, and `app` is the editor the block opens in. The
mirror learns a head's manifest root where it already reads its references
(`read_references`, `Graph::read`), as `Node::content`. A stale thumbnail is still shown (better
than an icon) while a new one is drawn. Nothing is drawn because a head moved; only because a
place asked for the picture and found it stale. A render whose picture's bytes equal the old
payload rewrites only the header (`BlobOp::SetHeader`). A render that fails (the app does not
start, or does not settle within `RENDER_TIMEOUT`) is remembered against that `source` for the
session, so it is not tried again until the content changes.

### Who draws it, and how many at once

- **Asking.** A place asks by being placed: each grid tile places a `ChildBlock` in Preview mode,
  so the grid's virtualization decides what asks, visible tiles first, and a tile that leaves
  drops its place, which drops its request and takes a render still queued for it off the queue.
  Nothing special-cases the screen. A render already running finishes and is stored.
- **Answering** (the host's thumbnail service, `be-host-stack/src/thumbnails.rs` for storage and
  the decode cache, its scheduling where previews are run: be-sdk-root's `Children` under a root,
  `compositor/editors.rs` under be-host's own UI):
  1. The block is open on this device with an editor running, or its replica is ahead of its
     head: show the live preview (step 1's picture of its preview screen). The filmstrip of the
     slide being edited stays live this way.
  2. Else a current thumbnail at least the place's size in pixels: decode it once (kept in a
     small cache of textures by thumbnail head) and offer it as `ChildPreview::Image`.
  3. Else: offer the stale thumbnail if any, else `ChildPreview::Waiting` (the placer shows its
     fallback), and queue a render.
- **Rendering.** At most `RENDERS_AT_ONCE` (2) at a time, the rest queued in the order they were
  asked. A render opens the block's editor for its preview view only, unplaced, at the
  thumbnail's size, and waits for a frame whose view is settled: a new `frame-report.settled`
  (nothing the view shows is still loading; be-sdk-beui sets it once the preview's `Loaded`
  boundary revealed and no child preview it places is still `Waiting`; built as
  `presented-frame.loading`), within `RENDER_TIMEOUT`
  (10 s). The host then reads that screen back from the GPU (the one place a picture leaves the
  GPU, since it is stored), closes the editor, encodes it off the frame, and writes it. An app
  started only for renders stops as an idle app does today.
- A block whose editor draws no preview (no `preview` in its manifest's views; folders,
  workspaces) gets no thumbnail and shows its label or icon as today. A locked block, a revision
  preview or a block out of reach is never rendered.

### Writing, syncing and keys

- **Who may write it.** Writing a shared thumbnail needs Edit on the source (the thumbnail's
  access is exactly the source's, so Edit on one is Edit on the other). The first write creates
  the thumbnail block under the source and then defines `THUMBNAIL` on the source from the loop
  once its open replica has sealed, as the search index is named; later writes replace the
  thumbnail's content (`write-content` with `replace`). Both go through the outbox, so a render
  made offline is published by the next drain.
- **Two devices at once.** The server keeps at most one thumbnail under a block, as it keeps one
  search index: a second create is refused, and the loser reads the winner's reference and
  replaces its content only if its own picture is of a newer `source`. Two replaces meet as a
  diverged blob, which takes one side; either is a good picture. Until the reference is
  published the server counts no thumbnail as held, so a race can leave an extra one: unheld,
  it is listed nowhere, goes with its block when that is trashed, and only someone who may edit
  the block can make one. A thumbnail or search index is never moved, to another block or to
  Detached, where its author's Manage would outlive their access to the block; it takes no share
  link and no ownership offer (by its type, `held_kind`).
- **Readers without Edit** cannot write one: the server cannot check pixels, and a viewer could
  otherwise change what every reader sees of a block they cannot change. They draw it as anyone
  does and keep it local only, in the refs database (`local_thumbnails`: block, `source`, and
  the picture sealed under the block's current data key, as the vault keeps its commits, so it
  is no more readable at rest than the block), at most `LOCAL_THUMBNAIL_BYTES` (64 MiB) kept,
  least recently shown dropped first, dropped for a block whose keys go (`keys_changed`) or that
  this account can no longer view, and never synced. A shared thumbnail that is current wins
  over a local one.
- **Keys.** A thumbnail is an ordinary block in its source's scope: its data key is wrapped
  under the scope key that covers the source, so exactly those who can open the source's scope
  open it, and it is rekeyed with that scope like any block below. The server holds it to that:
  `BlockNode::is_thumbnail` (the type under a block) has exactly its parent's access in
  `level_below`, whatever its authorship; it takes no grants or share links of its own, never
  moves out from under its source, is refused for ownership offers, and is refused with a
  detached or root parent. So it is never readable by someone who cannot read its block: an
  owner-only source leaves it owner-only, a block shared alone shares its thumbnail with it, and
  a share link to a folder reads it as it reads the block.
- **Accepted.** What a thumbnail shows of content later removed stays readable until it is drawn
  again, and in the few old states the server keeps of it, as the block's own history keeps that
  content for the same readers. A rotation reseals parts, which changes the manifest root, so
  each thumbnail in a rotated scope is drawn again once shown. The server learns that a block has
  a thumbnail and its size, as it learns any block's.

### What hides it

Folders and every listing an app hears come from content references, which never name it. Left
to do: search skips `THUMBNAIL_TYPE` as it skips the search index (indexing and catch-ups); `be
sync` writes no file for it; `transfer::collect` leaves it out of a block file and an import
brings none; `duplicate`, unlink and copies drop `THUMBNAIL` from the copy's defined metadata, so
a copy draws its own; version control's snapshots leave it out; the Inspect dialog counts it in
the block's size, as storage does.

## Steps

1. Built: **previews are pictures under a root.** be-sdk-root's `Children` keeps opening one
   editor for a previewed block's preview view but lists no layer for it: it names a picture
   per frame the editor presents that view (`shown-child.picture`: the surface and an image id
   within 48 bits), the host offers the placer's app a copy of that surface under the id
   (be-wasm-sandbox-host's `Sandbox::offer_surface`, be-host's `offer_pictures`) and tells it
   `ChildPreview::Image`, and be-root's paintings put the preview's painting where the placer
   drew the image. `ChildPreview::Composited` is gone. The web's sandbox offers no pictures yet.
2. Built: **the thumbnail block.** `be_block_graph::THUMBNAIL_TYPE`, `be_block::ThumbnailContent`
   (registered with the host's own types), `be_block_content::THUMBNAIL`. The graph's
   `BlockNode::takes_parent_access` (a search index or a thumbnail) gives exactly the parent's
   access and counts for no one's access above; the server refuses its grants, share links,
   moves to another block and ownership offers, keeps one held per block (`require_held_place`,
   `require_one_held`: as for search indexes, only a thumbnail the block's references hold
   counts) and a day of its old states. `be_block_graph::held_by_metadata` is what search skips.
   Block files leave it out and drop the reference; duplicates and version snapshots drop it.
   Left to step 4, where it is used: `Node::content` in the mirror.
3. Built: **loading frames.** `presented-frame.loading` lists the screens painted while their
   view still waited for something it shows. be-sdk-beui counts it for the preview view
   (`loading::Loads`: each `LoadingPane` shown, each child preview still `Waiting`), be-sdk
   carries it through `Frame::loading`, and be-sdk-root's `Embedded::loading(screen)` reads it.
   The plan's `frame-report.settled` became this, since a preview view sends no frame report.
4. Built, but for what follows: **rendering and the store.** be-host-stack's `thumbnails`
   (`Asked::Read`, which also answers the block's `source` now, and `Asked::Write`, which writes
   the `source` the render read before its editor opened). Under a root,
   be-sdk-root's `children/thumbnails.rs`: a preview first asks `host.thumbnail` (a current one
   of its place's shape and size is its picture, no editor opening; a block open here, or a
   thumbnail of another shape or smaller than the place, draws live); else it is queued,
   `RENDERS_AT_ONCE` at a time, drawn at the thumbnail's size, and a frame of that size with
   nothing loading is kept (`host.keep-thumbnail`: read back, offered to the placer at once,
   PNG, written). A render that fails is remembered per block and source and not run again for
   that content. "Open here" is an editor of the block attached (`be_host_stack::editing`). A preview whose
   block an editor shows live anywhere in the root (the slide a presentation edits) is drawn
   live, switching from a kept or queued picture as soon as that editor runs. A queued or asked
   preview counts as an editor opening, so a settle waits for its picture; a kept one does
   not. be-host keeps a kept thumbnail's pixels for its paintings (`painting::keep_pixels`).
   Readers without Edit keep theirs on the device (`Peer::keep_local_thumbnail`, refs table
   `LocalThumbnail`), as "Readers without Edit" describes. The host test reads `drive running` to
   check no editor stays open after a keep. A picture whose bytes the thumbnail
   holds already seals only its header, reusing the saved picture (`thumbnails::next_content`).
   Left: keeping a picture of a live preview that is saved.
5. Built: **the file tree's grid.** Each Large and Small icons tile places a `ChildBlock`
   preview (`labelled=false`, so a block whose editor draws none shows the tile's icon) over
   today's thumbhash or icon, which shows until the picture arrives. Host test
   `a_closed_blocks_tile_in_large_icons_shows_its_thumbnail`, which paints it again after a
   restart.
6. Guides: guides/apps/children.md (Preview under a root), guides/blocks/host.md (a Thumbnails
   section beside Search; Metadata names `THUMBNAIL`), guides/blocks/keys.md (thumbnails among
   the blocks that belong to what holds them).

## Open

- **The web.** The page's sandbox draws each app in a worker of its own and hands no surface to
  another (be-wasm-root-host's web `Root::offer_surface`, `offer_pixels` and `read_surface`
  answer nothing), so under a root on the web a preview stays waiting and no thumbnail is drawn
  or shown. It needs the page to pass a picture between workers (an `ImageBitmap`, as be-host's
  own web runtime offers previews) and to read one back.

## Rejected

- **An image block as the thumbnail.** The server cannot read metadata, so it could not tell a
  thumbnail from an image a person put under a block, and could not hold it to its source's
  access; it would also be offered to image editors, carry its own derived metadata, and be
  listed wherever images are.
- **The picture in the source's metadata.** Metadata rides in every commit of the source, so
  every render would be a commit of the source (moving its head, which would make the thumbnail
  stale at once), need a seal of its open session, and grow its history.
- **A derived metadata key, as the thumbhash is.** Derived metadata is computed by the type's
  module from content, which cannot draw: drawing needs the editor's app and a GPU.
- **Keying staleness on the head commit.** The define that names the thumbnail, and every rename,
  moves the head without changing what the preview shows.
- **Drawing again when an app is updated.** Every deploy would redraw every thumbnail; a
  thumbnail keeps its look until its content changes.
- **Drawing on every head change, or drawing a whole folder when it opens.** Only a place that
  asks draws, so cost follows what is looked at.
- **Viewers writing shared thumbnails.** Above: it lets someone who cannot change a block change
  what everyone sees of it.
- Artifacts are left out until the user says what "dynamic artifacts" should become: an
  artifact already names its source with a metadata reference (`ARTIFACT.source`).
