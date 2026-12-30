# Freezing the first block types

Databases and canvases become formats every later build reads, as texts, folders, images and files
are (projects/be3/guides/frozen_formats.md, which says what is frozen and how a format is).

## What is to be frozen

Freezing a root freezes all it holds, so they are more than their names say:

- database: `Database`, `DatabaseSchema` and `DatabaseView`, three block types;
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
   database in it (be-tool-frozen).
   Depends on: step 0 of projects/be3/plans/sheets_in_the_canvas.md, which settles how many blocks a table
   is and how a formula is stored.
   Before the freeze, as each could later only be added to by a
   second way of saying the same:
   - **A view names a column by a reference**: a field of the schema, or the inverse of a field of a
     database. `inverse_id` is a formula whose result views store.
   - **What two people set at once keeps both**: `hidden_fields` and the values a filter matches are
     maps, and what `DatabaseRelationOptions` and `DatabaseNumberOptions` hold are fields of
     `SchemaField`.
   - **A view sorts by a list**, not by one column.
   - **`Is` and `IsNot` go**, which are `AnyOf` and `NoneOf` of one value.
   - **The schema names its title**, set as its first text field is made. It is the first text
     field, so moving a column renames every row.
   - **A field's default is a value of any type**, not a choice's id.
   - **A relation has one stored form**, the row's `links` map, for a single link too, in place of
     `DatabaseValue::Relation`, `DatabaseValue::Links` and the map; a canvas's components hold the
     same map. Its value is a struct that keeps the fields it does not know, since a key can gain
     none. Where two people set a single link at once, the one with the lower key shows, and the
     next edit of the cell drops the other.
   - **A date is `Date` (days) or `LocalDateTime`** (no zone, the minutes as typed), and "now" and
     "today" are at the device's offset. `Datetime` holds local time as typed and UTC as "now". An
     instant in UTC is added when something needs it.
   - **What an edit writes back whole keeps the fields it does not know**: of what is left then,
     `DatabaseBlockOptions`, `RowRef`, `RowLink` and `DatabaseColor`.
   - **A short id's alphabet and derivation are recorded** by a test, and named in
     projects/be3/guides/frozen_formats.md: people write short ids down.
   - **The guide says a removed column's cells stay** in its rows, as undoing the removal needs them.

   Text cells stay plain strings, whole at each edit: a row's page is for long text. The other
   blocks a stored type names by a plain UUID stay so, as they are no references: a setting about a
   block (`PrefixRegistry.databases`, `OfflineSettings.workspaces`), what was open
   (`SavedDocument`), the picture a thumbnail is of, and a checkout's own bookkeeping (`clean`, a
   conflict's `block`, an operation's `checkout`).
5. **Freeze the canvas**, with a new snapshot.
   Depends on: step 4 (components hold `DatabaseValue`) and step 3 of
   projects/be3/plans/sheets_in_the_canvas.md (a table on a canvas).

   Before it, each a change of its own:
   - A frame, and a group, holds what lies in it. The design is with the coordinator.
   - A path's points are in units of their own, in one form, and the box is worked out from them. Two
     people who move a line and bend it at once both keep what they did.
   - A component whose schema is replaced gets the id of the new one (`Component`'s id is made from it).
   - Pixels are kept in tiles of 64×64, empty ones not at all: now a vertical line on a layer of 2048×2048
     writes all of its 16 MiB again.
   - `text_style` is a field for each part, as the rest of the style is, and the raster palette a list:
     of two parts or colours set at once one is lost now.
   - A card is written with its child's size after an edit, not as it is shown, if two devices with other
     text sizes are seen to rewrite it in turns.
   - A pen's stroke takes about 15 bytes a sample. Measured after compression against 16-bit steps before
     anything changes.

   What an edit writes back whole keeps the fields it does not know, though it is then no longer `Copy`:
   `CanvasPoint`, `CanvasPathPoint`, `CanvasBinding`, `CanvasTextStyle`, `CanvasGrid`, `CanvasPixel` and
   `CanvasPointsFrame`, those of them that are left. `CanvasStyle` and `CanvasTransform` are not saved.

   A test holds what changes old drawings with the same bytes: the text sizes behind S, M, L and XL, the
   text inset, `BINDING_GAP`, dashes and arrowheads, the outline a stroke gets from its pressures, and the
   hand-drawn lines a `seed` makes. The colours of the palette may improve, so no test holds them. The
   units are written at the fields: a point is one at 100 % zoom, rotation is in radians, pressure 0 to 1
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
