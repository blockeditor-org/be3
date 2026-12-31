# Frozen formats

What be3 saves is in part frozen: every later build must read what an earlier one saved. The rest
changes however a change needs, with no migrations, no renamed fields that keep reading their old
names and no fallbacks for old data.

A block whose content no longer reads says so
(projects/be3/guides/blocks/host.md, "Blocks saved by another build").

Every type be3 saves is a `Schema` type (`projects/be3/crates/be-wasm-schema`),
each `#[schema(frozen)]` or `#[schema(unfrozen)]`, its ids kept in its crate's
checked-in `schema.lock`. The marks say what is frozen; what follows is the same in words.

## What is frozen

**Block types.** Freezing a root freezes all it holds:

- text: `TextBlock`, and the `#block/<org>/<block>` URLs in its text;
- folder: `Folder` and `Workspace`, which share `FolderEntry`; a workspace is what holds the folders;
- image and file: `ImageHeader` and `FileHeader`;
- database: `Database`, a table with its fields and its own view, and `DatabaseView`, another view of
  one. A text cell is a plain string, whole at each edit: a row's page is for long text. How a row's
  short id is made from its id (`be_type_database::database::short_id`) is held by a test of recorded
  values: people write short ids down.

**What is beneath them.** A document is lost if any of these cannot be read, so they are frozen too:

- the encoding, and how a document splits into parts;
- commits, manifests, block metadata (each key's value too, as a tag's colour, `TagColor`), and the envelopes of sealed bytes;
- what a key is made from: the recovery phrase, derivation labels and inputs, associated data and
  what is hashed, how parts are packed and sealed, each held by a test of recorded values, as no type
  describes them; a backup's sealing has none, and is held by the snapshot of a server;
- access logs, signed logs and what an entry of one says (`Said`, `Payload`, `Authored`), key rows and the keys in them, escrow, mailbox letters, and the account
  block (contacts, link codes, retired keys). What a check of a log takes (`check_log`) it goes on
  taking: a stricter rule refuses a log already signed, and with it the block;
- the server's SQLite database, passkey rows among it, its objects, each at `objects/<the first two
  digits of its hash>/<the rest>`, and backups;
- the links people keep: `<server>/#invite/<code>`, `#contact/<code>` and `#share/<code>`;
- `.block` files;
- on a device, `be-refs.sqlite3` but for what "What is not frozen" names of it, and `accounts.sqlite3`, which
  holds the accounts and their identities' secrets. A local account has no server: its heads,
  summaries, keys, objects and logs are in the refs database and nowhere else.

## What is not frozen

- canvases, which are to be next (projects/be3/plans/freezing_block_types.md) with what else holds a
  table's types, the fields of a canvas's components (`DatabaseSchema`) and copied cells (`CellValue`), and every
  other block type, terminals, PDFs, audio and video among them: a text keeps its reference to one,
  whose content does not survive an update that changes it. An open document of such a type says so in a
  line across its top (be-sdk-shell's `SaidLost`), and where blocks are made its kind stands under "Lost
  when the app updates", but for what holds nothing a person made, such as settings (`setup` in a type's
  manifest, or for a type of the host's in be-host-stack's apps.rs). A person names
  tags, so a workspace's tags say it;
- checkouts and repositories. Freezing `Checkout` takes `written` and the names of changes set apart
  (`be_block_repository::apart`) as critical: a build that passes over the first takes blocks half
  written for what someone changed, and one that passes over the second takes such a change for a
  branch's;
- what an app writes to a block's signed log: `Said::bytes` is that app's own format, so a chat's
  messages may stop reading, though who wrote each and when still does;
- what a device or a person has set up: settings, profiles and their display and input settings, an
  organization's policies, sessions and tabs. A frozen workspace's metadata names some of them by a key
  that is frozen (its row prefixes, its tags, its home and its settings), so a later build finds the block,
  though not what is in it. Freezing them takes more than marking them: the values
  an edit writes back whole keep the fields they do not know (`SavedDocument`, `Arrangement`,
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
  ids match. The form of the greeting that tells them so never changes (`be_block_protocol::hello`: its
  first words, the build, a zero byte, and then what that build says), as one that does not read is taken
  for a lost connection. So nothing saved holds a type of theirs: it has a form of its own, but for what
  is itself signed or sealed (`EscrowKey`) and the letters in a mailbox (`Letter`), whose cases hold
  only ids, text and sealed bytes: those are frozen where they are.

## One format

Everything saved or signed is to use that one format
(projects/be3/decisions/everything_saved_or_signed_uses_one_format.md, which lists the exceptions).
Write nothing new any other way. A few things still do:
projects/be3/plans/unified_serialization.md, steps 16 and 17, moves them. An agent's credentials (`BE3_AGENT_CREDENTIALS`,
`AgentCredentials::bundle`) stay JSON: people paste them into other systems' settings, where no update
of be3 reaches them, so their fields are only ever added, never renamed. Until its step 16,
`projects/be3/crates/be-wasm-schema-json` reads and writes a `Schema` type as JSON from its descriptor
for app manifests and a standalone beui program's preferences; give it no new users.

## Changing or freezing a format

A frozen format changes only by adding to it:

- **SQLite.** Add tables, indexes and columns with a default to a database's `schema`;
  `be_lib_sqlite_schema::Database::prepare` adds them to an existing database on open. A table or
  column dropped, renamed, retyped or split, or a value written another way, needs a step
  (below).
  The words and numbers be-server writes into columns by hand (an access, a role, a kind) and the
  table numbers of be-refs.sqlite3 (`Table`) never change: a test in each crate writes them out.
- **`Schema` types** (commits, manifests, metadata, the refs database's rows, documents and
  their registers). One marked `#[schema(frozen)]` changes only as
  be-wasm-schema says and checks. A frozen type holds only frozen types, so freezing a
  document's root freezes all it holds. A block type's manifest says `frozen` too, or its
  documents and the picker say that an update loses them, where a template makes the type; a be-tool-cli test holds it to the type.
  An enum frozen `#[schema(closed)]` never gains a
  variant; one that may is `#[schema(grows)]`, which refuses a variant it does not know, or has an
  `#[schema(unknown)]` case that holds it, for whoever goes on with one (`KeptContact::Later`)
  (projects/be3/guides/blocks/content_types.md, "The stored form").
  The `Placed` fields of a frozen document are all it will ever have: a move names each of them, and
  an older build refuses one that names others.
  The compiler sees no further than a field of bytes: what is encoded into one (`AccountBlock`'s
  maps, a `Letter`'s cases, a blob column) is frozen by whoever encodes it.
  A struct keeps the fields a newer build gave it (`#[schema(unknown)]`), or says why it need not.
  One that is signed, sealed or written again by a build that would drop them is
  `#[schema(gains_critical)]`: such a build then refuses it, but only where a field it gained is used,
  as a field at its default is not written. A struct or a tuple always is, so a critical field of one
  is an `Option`. One every build has to read, whatever a
  newer one put in it, is `#[schema(never_critical)]`. What the device keeps of a block (`KeptSummary`)
  keeps no unknown field, as a server's next word of the block replaces the rest: a field that a local
  account needs, whose device alone has it, is `#[schema(critical)]`, or an older build loses it.
- **What changes how the rest is read is never a plain field**: an older build keeps a field it does
  not know but says nothing of it, and would show what is no longer so (the rows of a view whose
  filters a newer build joins by "or"). It comes as a variant of an enum that grows, or as a
  `#[schema(critical)]` field, which a `Model`'s field may be too: an older build then says that it
  does not read the object, and locks it. A `Model` takes no `gains_critical`, as it keeps what it
  does not know, so nothing but this rule holds one to it.
- **An entry of a `Map` is a key and a value only**: an older build drops a field beside them, so
  what an entry gains comes as a variant of its value or as a second map, and a key's struct is
  `#[schema(gains_critical)]`, or two keys could become one. An entry that is malformed, or a key
  given twice, leaves the whole map unread, not that entry alone.
- **What a new field says is checked as it is read**, never taken as checked when it was accepted:
  an older build keeps and passes on a field it does not know, and could not check it.
- **Keys and sealing.** Never change how an existing key is derived, a nonce
  is chosen or bytes are sealed. A new scheme needs a way to tell its data
  from the old, and the old stays readable.

Only builds of main write data that must outlive them. Two branches that each add a field to a
frozen type can give it the same id, so data a preview deployment or a dev server writes from
another branch may be misread later; it is thrown away, never kept.

## A step for a table

Each database is one `be_lib_sqlite_schema::Database`: the `schema` as this build declares it, and
the `steps` that bring an older build's to it. None has a step yet. To change what cannot be added
in place:

1. Append a step to `steps`, whose `before` is a copy of `schema` as it is on main. What was added
   in place since the step before has no number, so a database is brought to `before` first: it may
   be of any build in between.
2. Change `schema` to what it is to be.
3. Write the step's `run`: `Run::Sql`, or `Run::Rust` where rows are read and written again. It
   reads the old rows with its own copy of the types they were written with, which it alone keeps,
   since the build's own types go on changing. To change a table's columns, make a new table, fill
   it, drop the old one and rename the new. Neither begin nor commit; foreign keys are off while it
   runs and checked after.
4. Test it on rows of the build before, written out in the test. That it leads from `before` to
   `schema` is tested already (`Database::check`, in each crate with a database).

A constraint (a foreign key, `UNIQUE`, `CHECK`), a unique index on a table that is there, a
`COLLATE`, `AUTOINCREMENT`, `STRICT` or `WITHOUT ROWID` needs a step, also with a column that could
be added in place without it. A step that makes rows unique first settles those that are not: every
check of the databases runs on empty tables, so only its own test tells.

No test tells that a step changed after it was on main. Whoever writes the first step adds that
with it: a hash of its `before` and its SQL, recorded beside `KEPT`.

A step that was on main is never changed, moved or removed: databases exist that ran it, and its
place in the list is its number. A mistake in one is mended by another after it.

The number of steps a database had is its `user_version`, which a backup carries along, so a server
restores an older backup through the same steps. All that are missing, the additions and the new
number are one transaction. One that fails or does not arrive at `schema` is a
`SchemaError::Step`: the database is as it was, nobody is offered to delete it, and it is tried
again at the next open. A file SQLite finds corrupt meanwhile is `SchemaError::Database`, as at any
other time. A database with a higher number, or a table or column this build does not know, is
`SchemaError::Newer`: it is left alone, and the person is asked to update the app. That proves a
newer build; a row that does not read may as well be damaged, so there the person may also start
over.

The steps of `accounts.sqlite3` and `be-refs.sqlite3` run on the block stack's own thread, which
answers nothing meanwhile: after ten seconds the root says that the app does not respond
(`arrival::Silence`), and trying again from there begins the steps anew. The first step that can
take that long must therefore first have the stack tell the page that it is at work ("Updating your
data").

## The tests

- **A `Schema` type.** `#[schema(frozen)]` adds the test itself: it checks the type against
  its descriptor and golden bytes recorded in the crate's `schema.frozen`, and that `schema.lock`
  says from which id on it is frozen: a field added since must read where it is missing. A document's record
  holds what each field reads as until it is set, as a field equal to that is not saved: changing it
  would change every old document that never set it.
- **The tables of a database.** `KEPT`, beside each frozen database's test of `Database::check`, is
  the SQL that made one as it was frozen: `metadata.sql` in be-server, and `accounts.sql` in
  be-host-stack, which has a row in each table too, all of which
  `every_kept_accounts_database_opens_with_all_it_holds` reads. A change of `schema` that such a
  database does not take fails, as does one that `KEPT` lacks: add the SQL that brings one of the
  build before to it. `host.sqlite3` holds only settings, which are not to be frozen, so it keeps none.
- **A row of a device's.** The snapshot below has rows of most frozen tables of `be-refs.sqlite3`;
  `each_table_no_kept_device_has_a_row_of_reads_one_written_before` has one of each other.
- **Whole servers.** `projects/be3/crates/be-tool-frozen/src/snapshots/` holds zipped
  servers (a data directory and a backup of it, what a device keeps that has
  work waiting to be sent, and all that a local account has), made by the `freeze` example
  (`src/freeze.rs`) from `scene.rs` (whose doc comment lists what is in it) and its `tables.rs`, and listed in
  `SNAPSHOTS` (src/snapshots.rs). The scene holds only what is frozen, so that a change allowed to
  another type fails nothing. Its test serves each, with what ends by the clock moved on, and
  reads it as the host and `be` do: signing in by emailed code, token and phrase,
  keys, names, content and history, contacts, the escrow chain, links,
  invitations, what the device kept, read with no connection and then sent, what the
  local account has, opened and written on, and restoring the backup. Another test makes one and checks it the same way, so both keep up
  with the server. Take one to keep with:

```
./scripts/buck run //projects/be3/crates/be-tool-frozen:example-freeze -- $PWD/projects/be3/crates/be-tool-frozen/src/snapshots NAME
```

- **Block files.** `src/fixtures/` there holds what `be download` wrote of a folder with a text, an
  image, a file and the scene's tables, listed in `BLOCK_FILES` (src/block_file.rs). Its test uploads each into a new
  server as `be upload` does and reads it back. The `block-file` example writes another.

A type newly frozen has no record: its test fails with one to put into `schema.frozen`, and a scene
that holds it needs a snapshot of its own.

A snapshot, a fixture, a `schema.frozen` and the
values in `scene.rs` are what old data looks like, so editing or regenerating
one stops its test guarding that data, and a failure means the change broke
old data. The one exception is a type changed in a way older builds still read: its test then says
so, with the record that takes the place of its old one and keeps that one's bytes. Freezing
anything more also means listing it in this guide and in AGENTS.md.
