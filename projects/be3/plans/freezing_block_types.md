# Freezing the first block types

Depends on: projects/be3/plans/unified_serialization.md, steps 10 to 14.

Text, folders, canvases, databases and terminals become formats every later build reads, so an update
never costs anyone a block of these types. A block of any other type says clearly that it may not
survive one. projects/be3/guides/frozen_formats.md says how a format is frozen and tested.

## What is frozen

**Block types.** Freezing a root freezes all it holds, so the five are more than five:

- text: `TextBlock`, and the `#block/<org>/<block>` URLs in its text;
- folder: `Folder` and `Workspace`, which share `FolderEntry`; a workspace is what holds the folders;
- database: `Database`, `DatabaseSchema` and `DatabaseView`, three block types;
- canvas: the canvas's document, with rich text, `Grid` and `DatabaseValue`, which its components hold;
- terminal: `Terminal` (step 7 says how much of it).

**What is beneath them.** A frozen document is still lost if any of these cannot be read:

- the encoding, and how a document splits into parts;
- commits, manifests, block metadata, sealing and key derivation;
- access logs, key rows, escrow, and the account block (contacts, link codes, retired keys);
- the server's SQLite database, objects and backups;
- `.block` files;
- on a device, at least the refs database's outbox, which holds work not yet sent.

**Not frozen:** the app protocol, the server's protocol and presence. Builds refuse each other unless
their build ids match, and none of these is saved.

## What the history shows

- The five types' fields and variants are the same now as on Nov 5. Before that they grew mostly by
  enum variants (field types, views, filters, shapes). The canvas was remodelled on Oct 22 and
  changed again on Oct 25 and 31.
- What is beneath them still moves: since Nov 5, about 126 commits touched the keys crate and 64 the
  server's SQL schema, and `Commit` gained three fields.
- Text, folders, databases and the server were frozen once, from Oct 12 to Nov 5, and thawed since no
  real data was stored (`git show 175c85ab5b`).

## Steps

1. **Enums that can grow.** Nearly every enum in these types is `#[schema(closed)]`, and a frozen
   closed enum refuses a new variant, so no text language, shape, field type, view or filter could
   ever be added. A document keeps a value it cannot read and locks its object, so let an enum held
   by a document's field gain variants, or open these enums; choose one rule for all of them.
2. **Edits not yet sealed survive an update.** A journal's tag hashes the descriptors
   (`session_tag`, be-sdk-type-guest), so adding or renaming a field drops the edits since the last
   seal, usually the last 30 seconds'. Accept a journal whose formats this build can still read.
   Depends on: step 3.
3. **Edits name fields by id.** be-block-model's `Change` names a field by its place in the source,
   which the tag does not cover, so reordering fields can replay an edit onto another field. Use the
   ids in `schema.lock`.
4. **Settings are not wiped by an added field.** A block the host holds itself (settings, input
   remaps) is reset without asking when its schema's stamp differs at all. Reset one only when it
   cannot be read.
5. **The warning.** A block of an unfrozen type shows a standing badge that it may not survive an
   update, and so does its entry in the add menu; the host knows which types are frozen
   (`kind.frozen`). One that no longer reads offers Reset, Delete and Try anyway, which
   `be_host_stack` still implements and no screen offers.
6. **Tidying each type**, while its bytes may still change:
   - text: hold the language as a name rather than an enum of five;
   - database: a relation has three stored forms (`DatabaseValue::Relation`, `DatabaseValue::Links`
     and the `links` map); keep one. Make `Database.schema` and `DatabaseView.database` `BlockRef`s,
     as a walk of stored bytes does not see a plain UUID as a reference;
   - canvas: `opacity`, `scale` and `stroke_width` read as 0 when missing. Give each its real default.
7. **The terminal's document.** It is also how a running shell reaches its viewers: the host's
   session id, the shell, cursor, size, colours and both screens. Proposed: freeze only the
   scrollback and title, and move the rest out of what is saved. Not decided: ask the user first.
8. **Freeze storage, text, `Folder` and `Workspace` together**, with a whole-server snapshot and a
   `.block` fixture in be-block-frozen. Update projects/be3/guides/frozen_formats.md and the design
   principle in AGENTS.md that says no format is frozen (the user approves that edit).
   Depends on: steps 1 to 6.
9. **Freeze the database types**, then the canvas, then the terminal, each with a new snapshot.
   Depends on: steps 7 and 8.
