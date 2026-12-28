# Freezing the first block types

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
  what is hashed, each held by a test of recorded values, as no type describes them; a backup's sealing
  has none, and is held by the snapshot of step 5;
- access logs, signed logs, key rows and the keys in them, escrow, mailbox letters, and the account
  block (contacts, link codes, retired keys);
- the server's SQLite database, passkey rows among it, its objects and backups;
- `.block` files;
- on a device, at least the refs database's outbox, which holds work not yet sent, and
  `accounts.sqlite3`, which holds the accounts and their identities' secrets.

**Not frozen** (decided):

- terminals, and every other block type, PDF, audio and video among them: a frozen canvas or text
  keeps its reference to one, whose content may not survive an update;
- what a device or a person has set up: settings, profiles and their display and input settings, an
  organization's policies, sessions and tabs. Freezing them takes more than marking them: the values
  an edit writes back whole keep the fields they do not know (`SavedDocument`, `Arrangement`,
  `ScreenPlace`, `OfflineChoice` and the preferences);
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

4. **The warning.** A block of an unfrozen type shows a standing badge that it may not survive an
   update, and so does its entry in the add menu; the host knows which types are frozen
   (`kind.frozen`).
5. **Freeze storage, text, `Folder`, `Workspace`, images and files together**, with a whole-server
   snapshot and a `.block` fixture in be-tool-frozen. A snapshot's device is a peer, which keeps no `accounts.sqlite3`: beside
   be-host-stack's store a test records that database's `CREATE` statements with a row of each table,
   and finds the accounts and secrets in it as this build opens it. A text's language is blank for Markdown, which
   it means for good. A struct keeps the fields it does not know (`#[schema(unknown)]`),
   as the headers, contacts, pins, artifacts and commits do, or says why it need not. Update
   projects/be3/guides/frozen_formats.md, and AGENTS.md: a plain list, written by hand, of what is
   frozen, in place of "no format is frozen yet" (the user approves that edit).
   Two places take a value of any type, so nothing says when an unfrozen one is kept there:
   `MetaKey::new`, where `const { assert!(T::FROZEN) }` then refuses one as it compiles (it takes
   freezing `Thumbhash`, `Artifact`, `DeletedFrom`, `BlockRef` and `TagColor`), and `refs::row`,
   whose tables mostly hold what is made again: only the outbox's write asserts it (`Waits`).
   `KeyKind` is frozen closed: a key of a kind a build does not know has no label it could be
   opened by, and wherever one kind is told from the rest an unknown one would pass for the rest.
   How a saved part is named never gains a kind
   (projects/be3/decisions/the_kinds_of_a_saved_part_are_closed.md).
   Depends on: step 4.
6. **The database types, tidied and frozen**, with a new snapshot. A relation has three stored forms
   (`DatabaseValue::Relation`, `DatabaseValue::Links` and the `links` map); keep one that a canvas's
   components, which hold values and no such map, can hold too. A `RowRef` and a relation
   field name their database by a `BlockRef`, so it is a reference of the block. The other blocks a stored type names
   by a plain UUID stay so, as they are no references: a setting about a block
   (`PrefixRegistry.databases`, `OfflineSettings.workspaces`), what was open (`SavedDocument`), the
   picture a thumbnail is of, and a checkout's own bookkeeping (`clean`, a conflict's `block`, an
   operation's `checkout`). What an edit writes back whole keeps the fields it does not know:
   `DatabaseNumberOptions`, `DatabaseBlockOptions`, `DatabaseRelationOptions`, `DatabaseViewSort`,
   `RowRef`, `RowLink` and `DatabaseColor`.
   Depends on: step 5.
7. **Freeze the canvas**, with a new snapshot. What an edit writes back whole keeps the fields it
   does not know, though it is then no longer `Copy`: `CanvasStyle`, `CanvasTextStyle`, `CanvasGrid`,
   `CanvasTransform`, `CanvasPoint`, `CanvasPathPoint`, `CanvasBinding` and `CanvasPointsFrame`.
    Depends on: step 6.

## When another type is frozen

No step freezes these; whichever does has more to settle than its bytes.

- Its enums say whether they grow, `#[schema(closed)]` as they are now: `TagColor` (a workspace's
  tags), `MapColor`, `ChatEntry`, and the repository's `Action` and `ConflictKind`.
- A settings map (what `DisplaySettings` holds by screen) says of an entry it does not read that it
  is there, as a database's cell does. It shows nothing of one now.

Builds of different versions edit no block together, as each refuses a session of another's formats.
Letting them, by a range of versions that agree, needs an ordered edit over a value that one of them
does not read to land alike on both, which it does not: the older one refuses it.
