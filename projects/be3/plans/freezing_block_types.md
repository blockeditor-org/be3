# Freezing the first block types

Depends on: projects/be3/plans/unified_serialization.md, steps 10 to 14.

Text, folders, canvases, databases, images and files become formats every later build reads, so an
update never costs anyone a block of these types. A block of any other type says clearly that it may
not survive one. projects/be3/guides/frozen_formats.md says how a format is frozen and tested.

## What is frozen

**Block types.** Freezing a root freezes all it holds, so they are more than their names say:

- text: `TextBlock`, and the `#block/<org>/<block>` URLs in its text;
- folder: `Folder` and `Workspace`, which share `FolderEntry`; a workspace is what holds the folders;
- database: `Database`, `DatabaseSchema` and `DatabaseView`, three block types;
- canvas: the canvas's document, with rich text, `Grid` and `DatabaseValue`, which its components hold;
- image and file: `ImageHeader` and `FileHeader`. A picture in a canvas or a text is a block of its own
  that they refer to, so a frozen canvas would otherwise lose its pictures.

**What is beneath them.** A frozen document is still lost if any of these cannot be read:

- the encoding, and how a document splits into parts;
- commits, manifests, block metadata, and the envelopes of sealed bytes;
- what a key is made from: the recovery phrase, derivation labels and inputs, associated data and
  what is hashed, each held by a test of recorded values, as no type describes them;
- access logs, signed logs, key rows and the keys in them, escrow, mailbox letters, and the account
  block (contacts, link codes, retired keys);
- the server's SQLite database, passkey rows among it, its objects and backups;
- `.block` files;
- on a device, at least the refs database's outbox, which holds work not yet sent.

**Not frozen** (decided):

- terminals, and every other block type, PDF, audio and video among them: a frozen canvas or text
  keeps its reference to one, whose content may not survive an update;
- journals: the edits no seal holds yet are lost by an update that changes a format they are written in
  (projects/be3/decisions/a_journal_is_tagged_by_its_formats.md;
  projects/be3/plans/deferred/unsealed_edits_survive_an_update.md);
- thumbnails and search indexes, which are made again;
- the app protocol, the server's protocol and presence. Builds refuse each other unless their build
  ids match, and none of these is saved.

## What the history shows

- The fields and variants of text, folders, canvases and databases are the same now as on Nov 5.
  Before that they grew mostly by enum variants (field types, views, filters, shapes). The canvas was
  remodelled on Oct 22 and changed again on Oct 25 and 31.
- What is beneath them still moves: since Nov 5, about 126 commits touched the keys crate and 64 the
  server's SQL schema, and `Commit` gained three fields.
- Text, folders, databases and the server were frozen once, from Oct 12 to Nov 5, and thawed since no
  real data was stored (`git show 175c85ab5b`).

## Steps

1. **A value this build cannot read is kept and shown.** A document read by a build older than its
   writer (after a rollback, or from an imported file) keeps a register it cannot read and locks its
   object, but nothing says so: a text of an unknown language refuses typing without a word, and an
   entity of an unknown shape is not drawn. A map drops an entry it cannot read (`Map::read`), so a
   database's cell looks empty and can be written over. Keep such an entry and lock it as a register
   is, and show both kinds as made by a newer version, with a placeholder where nothing can be drawn.
2. **Enums that can grow.** Nearly every enum in these types is `#[schema(closed)]`, and one frozen
   closed can never gain a variant, so no text language, shape, field type, view or filter could ever
   be added. Add one marker, `#[schema(grows)]`: the enum may gain variants, and only a holder that
   keeps what it cannot read (a register, a map's entry) may hold it, which the derive checks.
   `Other(UnknownVariant)` is not for these: it is not `Copy`, and every match would need a case for it.
   The same is decided for each closed enum beneath the documents (`Admits`, `Placement`, `Level`,
   `CommitKind`), where a value not understood is refused (unified_serialization.md, step 11).
   Depends on: step 1.
3. **A field's blank is recorded.** A field equal to its blank is not saved, so changing the blank
   changes every old document that never set it, and nothing would notice (`TextIndentation`'s two
   spaces are in a hand-written `Default`). Record each `Model` field's blank in `schema.frozen`.
4. **Settings are not wiped by an added field.** A block the host holds itself (settings, input
   remaps) is reset without asking when its schema's stamp differs at all. Reset one only when it
   cannot be read.
5. **The warning.** A block of an unfrozen type shows a standing badge that it may not survive an
   update, and so does its entry in the add menu; the host knows which types are frozen
   (`kind.frozen`). One that no longer reads offers Reset and Delete, and one that reads but was
   reshaped Try anyway too, which `be_host_stack` still implements and no screen offers.
6. **A journal's tag covers the order of fields.** be-block-model's `Change` names a field by its
   place in the source, and the tag (`session_tag`, be-sdk-type-guest) hashes descriptors, which are
   sorted by id, so after a reorder an edit can be replayed onto another field. Hash the order too.
7. **Text, tidied** while its bytes may still change: hold the language as a name rather than an enum of
   five.
8. **Freeze storage, text, `Folder`, `Workspace`, images and files together**, with a whole-server
   snapshot and a `.block` fixture in be-block-frozen. Every frozen struct a build writes back keeps the
   fields it does not know (`#[schema(unknown)]`), so an older one drops nothing. Update projects/be3/guides/frozen_formats.md and
   the design principle in AGENTS.md that says no format is frozen (the user approves that edit).
   Depends on: steps 1 to 7.
9. **The database types, tidied and frozen**, with a new snapshot. A relation has three stored forms
   (`DatabaseValue::Relation`, `DatabaseValue::Links` and the `links` map); keep one that a canvas's
   components, which hold values and no such map, can hold too. Make `Database.schema` and
   `DatabaseView.database` `BlockRef`s, as a walk of stored bytes does not see a plain UUID as a
   reference.
   Depends on: step 8.
10. **Freeze the canvas**, with a new snapshot.
    Depends on: step 9.
