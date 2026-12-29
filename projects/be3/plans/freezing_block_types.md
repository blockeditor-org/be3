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
  has none, and is held by the snapshot of step 3;
- access logs, signed logs, key rows and the keys in them, escrow, mailbox letters, and the account
  block (contacts, link codes, retired keys);
- the server's SQLite database, passkey rows among it, its objects and backups;
- `.block` files;
- on a device, `be-refs.sqlite3` but for what "Not frozen" names of it, and `accounts.sqlite3`, which
  holds the accounts and their identities' secrets. A local account has no server: its heads,
  summaries, keys, objects and logs are in the refs database and nowhere else.

**Not frozen** (decided):

- terminals, and every other block type, PDF, audio and video among them: a frozen canvas or text
  keeps its reference to one, whose content may not survive an update;
- what a device or a person has set up: settings, profiles and their display and input settings, an
  organization's policies, sessions and tabs. Freezing them takes more than marking them: the values
  an edit writes back whole keep the fields they do not know (`RecentBlock`, `Arrangement`,
  `ScreenPlace`, `OfflineChoice` and the preferences);
- journals, and the edits kept or set aside for a replica (`Table::JournalBase`, `JournalEntry`,
  `OpenEdits`, `OpenEdit`, `SetAside`): the edits no seal holds yet are lost by an update that changes a format they are written in
  (projects/be3/decisions/a_journal_is_tagged_by_its_formats.md;
  projects/be3/plans/deferred/unsealed_edits_survive_an_update.md);
- thumbnails and search indexes, which are made again, and in the refs database the listings
  (`Listing`, `ListingEntry`, `ListedThrough`), the access logs checked so far (`Logs`, `LogPlace`),
  local thumbnails, the names shown of contacts (`ContactNames`, `NameCards`) and what is still to be
  announced (`Announcement`). `LogRedactions` and `LetGo` are frozen;
- the app protocol, the server's protocol and presence. Builds refuse each other unless their build
  ids match. So nothing saved holds a type of theirs: it has a form of its own, but for what
  is itself signed or sealed (`EscrowKey`) and the letters in a mailbox (`Letter`), whose cases hold
  only ids, text and sealed bytes: those are frozen where they are.

## What the history shows

- The fields and variants of text, folders, canvases and databases are the same now as on Nov 5.
  Before that they grew mostly by enum variants (field types, views, filters, shapes). The canvas was
  remodelled on Oct 22 and changed again on Oct 25 and 31.
- What is beneath them still moves: since Nov 5, about 126 commits touched the keys crate and 64 the
  server's SQL schema, and `Commit` gained three fields.
- Text, folders, databases and the server were frozen once, from Oct 12 to Nov 5, and thawed since no
  real data was stored (`git show 175c85ab5b`).

## Steps

1. **What holds it.** `refs::row` asserts that what it writes is frozen, but for the tables under "Not
   frozen", and `MetaKey::new` does (it takes freezing `Thumbhash`, `Artifact`, `DeletedFrom`,
   `BlockRef` and `TagColor`). A test
   beside be-host-stack's store records `accounts.sqlite3`'s `CREATE` statements with a row of each
   table, and finds the accounts and secrets in it as this build opens it. `host.sqlite3` needs none:
   it holds settings.
   Depends on: for the asserts, the marking of step 3.

2. **The warning.** A block of an unfrozen type shows a standing badge that it may not survive an
   update, and so does its entry in the add menu; the host knows which types are frozen
   (`kind.frozen`).
3. **Freeze storage, text, `Folder`, `Workspace`, images and files together**, with a whole-server
   snapshot and a `.block` fixture in be-tool-frozen, both from the same build. A text's language is blank for Markdown, which
   it means for good. Update
   projects/be3/guides/frozen_formats.md, and AGENTS.md: a plain list, written by hand, of what is
   frozen, in place of "no format is frozen yet" (the user approves that edit; drafted below).
   `KeyKind` is frozen closed: a key of a kind a build does not know has no label it could be
   opened by, and wherever one kind is told from the rest an unknown one would pass for the rest.
   How a saved part is named never gains a kind
   (projects/be3/decisions/the_kinds_of_a_saved_part_are_closed.md).
   Depends on: steps 1 and 2.
4. **The database types, tidied and frozen**, with a new snapshot. A relation has three stored forms
   (`DatabaseValue::Relation`, `DatabaseValue::Links` and the `links` map); keep one that a canvas's
   components, which hold values and no such map, can hold too. A `RowRef` and a relation
   field name their database by a `BlockRef`, so it is a reference of the block. The other blocks a stored type names
   by a plain UUID stay so, as they are no references: a setting about a block
   (`PrefixRegistry.databases`, `OfflineSettings.workspaces`), what was opened (`RecentBlock`), the
   picture a thumbnail is of, and a checkout's own bookkeeping (`clean`, a conflict's `block`, an
   operation's `checkout`). What an edit writes back whole keeps the fields it does not know:
   `DatabaseNumberOptions`, `DatabaseBlockOptions`, `DatabaseRelationOptions`, `DatabaseViewSort`,
   `RowRef`, `RowLink` and `DatabaseColor`.
   Depends on: step 3.
5. **Freeze the canvas**, with a new snapshot. What an edit writes back whole keeps the fields it
   does not know, though it is then no longer `Copy`: `CanvasStyle`, `CanvasTextStyle`, `CanvasGrid`,
   `CanvasTransform`, `CanvasPoint`, `CanvasPathPoint`, `CanvasBinding` and `CanvasPointsFrame`.
   Depends on: step 4.

### Draft for AGENTS.md

In place of "Ignore backward compatibility for data":

> - Some data is frozen: every later build must read what an earlier one wrote
>   (projects/be3/guides/frozen_formats.md). No update may lose it.
>   - **Never changes:** how a value is encoded; how a key is derived from a recovery phrase or a
>     link's code, and how bytes are sealed, signed and hashed; the shape of what is signed as a whole
>     or names a row (`SignedBytes`, `Reduced`, the keys of the device's rows); the ids of fields,
>     variants, metadata keys and block types; and the enums marked closed, such as the kinds of key
>     and the levels of access. Another way of doing one of these is a new thing beside the old,
>     which stays readable.
>   - **Only gains fields and cases:** the documents of texts, folders and workspaces, the headers of
>     images and files, commits, manifests, block metadata, access logs and signed logs, contacts and
>     links in the account's block, letters, `.block` files, and the values in the device's rows. An
>     agent's credentials too, which are JSON. A type marked `#[schema(gains_critical)]` gains only
>     critical fields.
>   - **Changes by a migration:** the tables of the server's `metadata.sqlite` and of a device's
>     `be-refs.sqlite3` and `accounts.sqlite3`, each by a step in its `Database`.
> - Everything else changes however a change needs, with no migrations and no fallbacks: every other
>   block type, settings, the edits no commit holds yet, thumbnails, search indexes, and the
>   protocols between builds.

Right after the freeze:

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
   Depends on: step 3.

## When another type is frozen

No step freezes these; whichever does has more to settle than its bytes.

- Its enums say whether they grow, `#[schema(closed)]` as they are now: `TagColor` (a workspace's
  tags), `MapColor`, `ChatEntry`, and the repository's `Action` and `ConflictKind`.
- A settings map (what `DisplaySettings` holds by screen) says of an entry it does not read that it
  is there, as a database's cell does. It shows nothing of one now.

Builds of different versions edit no block together, as each refuses a session of another's formats.
Letting them, by a range of versions that agree, needs an ordered edit over a value that one of them
does not read to land alike on both, which it does not: the older one refuses it.
