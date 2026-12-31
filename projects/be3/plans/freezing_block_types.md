# Freezing the first block types

Databases and canvases become formats every later build reads, as texts, folders, images and files
are (projects/be3/guides/frozen_formats.md, which says what is frozen and how a format is).

## What is to be frozen

Freezing a root freezes all it holds, so they are more than their names say:

- database: `Database`, a table with its fields and its own view; `DatabaseView`, another view of one; and
  `DatabaseSchema`, the fields of a canvas's components;
- canvas: the canvas's document, with rich text, `Grid` and `DatabaseValue`, which its components hold.

## What the history shows

- The fields and variants of text, folders, canvases and databases are the same now as on Nov 5.
  Before that they grew mostly by enum variants (field types, views, filters, shapes). The canvas was
  remodelled on Oct 22 and changed again on Oct 25 and 31.
- What is beneath them still moves: since Nov 5, about 126 commits touched the keys crate and 64 the
  server's SQL schema, and `Commit` gained three fields.
- Text, folders, databases and the server were frozen once, from Oct 12 to Nov 5, and thawed since no
  real data was stored (`git show 175c85ab5b`).

## Steps

4. **The database types, tidied and then frozen**, with a new snapshot whose scene has a tracker
   database in it (be-tool-frozen), and in that each kind of field and value, and a column of each setting.
   Formulas and styles come after, as additions: a formula is frozen once step 2 of
   projects/be3/plans/sheets_in_the_canvas.md has settled what its text means.

   Done: a row says when it was made and by whom (`DatabaseRow::made`); no column shows it yet.

   Text cells stay plain strings, whole at each edit: a row's page is for long text. The other
   blocks a stored type names by a plain UUID stay so, as they are no references: a setting about a
   block (`PrefixRegistry.databases`, `OfflineSettings.workspaces`), what was open
   (`SavedDocument`), the picture a thumbnail is of, and a checkout's own bookkeeping (`clean`, a
   conflict's `block`, an operation's `checkout`).
5. **Freeze the canvas**, with a new snapshot.
   Depends on: step 4 (components hold `DatabaseValue`) and step 3 of
   projects/be3/plans/sheets_in_the_canvas.md (a table on a canvas).

   Before it, a change of its own, **an embed is stored as a picture**.
   Depends on: step 2 of projects/be3/plans/simpler_subeditors.md (embeds are previews).
   - `CanvasShape::Block` is the one shape of an embed: `Editor` and `Image` go, and so does `Entity::scale`.
     It turns, fades and is resized as a picture is.
   - `area` is the box of the picture alone. What is drawn around it lies outside and is not stored.
   - The three rules are written at `area`. The block is laid out at its own size, which its editor says and the
     canvas never saves, or at 640 by 480 if it says none. The picture is fitted into `area` whole, centred,
     in its own proportions. A resize keeps those, writes `area` and `position` only, and never gives the
     block more room.
   - An embed is added with a default box, and the device that added it writes the child's own size once, in the
     same undo step. If it goes offline, the write is sent when it is back, as any edit is. If it closes the
     canvas before the child says its size, the default box stays: neither another device nor a later start
     writes it. After that only a person's resize does, so two devices with other text sizes never rewrite
     a card in turns.
   - Without a picture (no access, or the block is not there yet) the same box says so, and nothing about its
     place depends on the child. No picture of the block is saved, as it would show it to who may not read it.
   - `block` says that a field which chooses what is shown of it (a view, a page, a crop) has to be
     `#[schema(critical)]`; a caption is a plain field.
   - `an_old_canvas_looks_as_it_did` holds the three rules, the fixed size, and what the box shows without a
     picture.

   What an edit writes back whole keeps the fields it does not know, though it is then no longer `Copy`:
   `CanvasPoint`, `CanvasArea`, `CanvasStretch`, `CanvasBinding`, `CanvasGrid` and `CanvasPixel`, those of
   them that are left. `CanvasStyle`, `CanvasTextStyle`, `CanvasTransform` and `CanvasPathPoint` are not saved.

   The units are written at the fields: a point is one at 100 % zoom, rotation is in radians, pressure 0 to 1
   with 0.5 for a mouse, and a pixel is sRGB with its alpha not multiplied in.

   These wait, as a frozen type takes them later: positions as `f64` (a field may widen), new shapes, fills
   and arrowheads, and deeper pixels (a field of their own). It also freezes the marks of be-lib-sequence.

Not waiting for the others:

6. **A block whose damaged row the server cannot make good can be started over.** A damaged `Unsure`,
   `Awaited`, `Replaced`, `LogHead` or `LogForks` row of a block a server has keeps it closed at every start
   (`Table::unread`), and so does a damaged `Summary` or `Head` of a local account's block. Of its settings
   or its session that keeps the whole account closed, as nothing is made in their place. The page offers to go on without it, only for a damaged row, never for a newer
   build's. `LogHead` and `LogForks` are never fetched again in silence, as they guard against a
   server that rewrites its log: the page says that this device can no longer tell whether what it
   saw of the log before was changed. `Logs` and `LogPlace` guard the access logs the same way, and are
   dropped and checked again from nothing where they do not read, which lets a server show an older
   log than this device had checked: keep the length and root of each apart, frozen, so that only a
   log that goes on from there is taken.

## When another type is frozen

No step freezes these; whichever does has more to settle than its bytes.

- Its enums say whether they grow, `#[schema(closed)]` as they are now: `MapColor`, `ChatEntry`, and the repository's `Action` and `ConflictKind`.
- A settings map (what `DisplaySettings` holds by screen) says of an entry it does not read that it
  is there, as a database's cell does. It shows nothing of one now.

Builds of different versions edit no block together, as each refuses a session of another's formats.
Letting them, by a range of versions that agree, needs an ordered edit over a value that one of them
does not read to land alike on both, which it does not: the older one refuses it.
