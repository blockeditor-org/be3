# Frozen formats

Nothing be3 saves is frozen yet. No real data is stored, so every format
changes freely: the server's data directory and backups, what its objects and
rows hold, block files, block content, the network protocol, the local app API
and the host's own files. Don't keep backward compatibility for any of it: no
migrations, no renamed fields that keep reading their old names, no fallbacks
for data an earlier build wrote. A user or developer whose data an earlier
build wrote deletes it.

A block whose content no longer reads says so
(projects/be3/guides/blocks/host.md, "Blocks saved by another build").

Every type be3 saves is a `Schema` type (`projects/be3/crates/be-wasm-schema`),
each `#[schema(frozen)]` or `#[schema(unfrozen)]`, its ids kept in its crate's
checked-in `schema.lock`; every one is unfrozen. The tools to freeze a format
stay, so freezing later is a matter of marking types and adding data. What is to be
frozen first, and what comes before it, is in projects/be3/plans/freezing_block_types.md.

Everything saved or signed is to use that one format
(projects/be3/decisions/everything_saved_or_signed_uses_one_format.md, which lists the exceptions).
Write nothing new any other way. A few things still do:
projects/be3/plans/unified_serialization.md, steps 16 and 17, moves them. An agent's credentials (`BE3_AGENT_CREDENTIALS`,
`AgentCredentials::bundle`) stay JSON: people paste them into other systems' settings, where no update
of be3 reaches them, so their fields are only ever added, never renamed. Until its step 16,
`projects/be3/crates/be-wasm-schema-json` reads and writes a `Schema` type as JSON from its descriptor
for app manifests and a standalone beui program's preferences; give it no new users.

## Freezing a format later

A frozen format is one every later build must read, forever. It then changes
only by adding to it:

- **SQLite.** Add tables, indexes and columns with a default to a database's `schema`;
  `be_lib_sqlite_schema::Database::prepare` adds them to an existing database on open. A table or
  column dropped, renamed, retyped or split, or a value written another way, needs a step
  (below).
- **`Schema` types** (commits, manifests, metadata, the refs database's rows, documents and
  their registers). Mark them `#[schema(frozen)]`; what they may change then is
  be-wasm-schema's to say and check. A frozen type holds only frozen types, so freezing a
  document's root freezes all it holds. A block type's manifest says `frozen` too, or its tabs and
  the add menu mark it as early (`be_sdk_beui::early_badge`); a be-tool-cli test holds it to the type.
  An enum frozen `#[schema(closed)]` never gains a
  variant; one that may is `#[schema(grows)]`
  (projects/be3/guides/blocks/content_types.md, "The stored form").
  A struct keeps the fields a newer build gave it (`#[schema(unknown)]`), or says why it need not.
  One that is signed, sealed or written again by a build that would drop them is
  `#[schema(gains_critical)]`: such a build then refuses it, but only where a field it gained is used,
  as a field at its default is not written. A struct or a tuple always is, so a critical field of one
  is an `Option`. One every build has to read, whatever a
  newer one put in it, is `#[schema(never_critical)]`. What the device keeps of a block (`KeptSummary`)
  keeps no unknown field, as a server's next word of the block replaces the rest: a field that a local
  account needs, whose device alone has it, is `#[schema(critical)]`, or an older build loses it.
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

A constraint (a foreign key, `UNIQUE`, `CHECK`) needs a step, also with a column that could be added
in place without it.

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
  its descriptor and golden bytes recorded in the crate's `schema.frozen`. A document's record
  holds what each field reads as until it is set, as a field equal to that is not saved: changing it
  would change every old document that never set it.
- **The tables of a database.** A change of `schema` that a database already out there does not
  take shows only as one is opened that an earlier build wrote (`Database::check` tests the steps alone). A snapshot of a whole server (below)
  holds the server's and `be-refs.sqlite3`. `accounts.sqlite3` is written out, its `CREATE`
  statements and a row in each table, in
  `projects/be3/crates/be-host-stack/src/accounts/store/tests/accounts.sql`, which a test opens
  (`every_kept_accounts_database_opens_with_all_it_holds`); another holds the last one recorded to
  `SCHEMA`, so a change of it is recorded too. `host.sqlite3` holds only settings,
  which are not to be frozen.

The rest exist with zero instances:

- **Whole servers.** `projects/be3/crates/be-tool-frozen/src/snapshots/` holds zipped
  servers (a data directory and a backup of it, what a device keeps that has
  work waiting to be sent, and all that a local account has), made by the `freeze` example
  (`src/freeze.rs`) from `scene.rs` (whose doc comment lists what is in it) and listed in
  `SNAPSHOTS` (src/snapshots.rs), which is empty. Its test serves each and
  reads it as the host and `be` do: signing in by emailed code, token and phrase,
  keys, names, content and history, contacts, the escrow chain, links,
  invitations, what the device kept, read with no connection and then sent, what the
  local account has, opened and written on, and restoring the backup. Another test makes one and checks it the same way, so both keep up
  with the server. Take one to keep with:

```
./scripts/buck run //projects/be3/crates/be-tool-frozen:example-freeze -- $PWD/projects/be3/crates/be-tool-frozen/src/snapshots NAME
```

- **Block files.** The `block-file` example of `projects/be3/crates/be-tool-frozen` writes a
  `.block` fixture (a folder with a text block and a linked tracker database);
  a test that uploads it into a new server as `be upload` does and reads it
  back would guard it.

Once something is frozen, a snapshot, a fixture, a `schema.frozen` and the
values in `scene.rs` are what old data looks like, so editing or regenerating
one stops its test guarding that data, and a failure means the change broke
old data. Freezing anything also means listing it in this guide and changing
the design principle in AGENTS.md.
