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
projects/be3/plans/unified_serialization.md, steps 16 and 17, moves them. Until its step 16,
`projects/be3/crates/be-wasm-schema-json` reads and writes a `Schema` type as JSON from its descriptor
for app manifests and a standalone beui program's preferences; give it no new users.

## Freezing a format later

A frozen format is one every later build must read, forever. It then changes
only by adding to it:

- **SQLite.** Add tables, indexes and columns with a default;
  `be_lib_sqlite_schema::ensure` adds them to an existing database on open.
  Never drop, rename or retype a column, or change how a value in one is
  written.
- **`Schema` types** (commits, manifests, metadata, the refs database's rows, documents and
  their registers). Mark them `#[schema(frozen)]`; what they may change then is
  be-wasm-schema's to say and check. A frozen type holds only frozen types, so freezing a
  document's root freezes all it holds. An enum frozen `#[schema(closed)]` never gains a
  variant; one that may is `#[schema(grows)]`
  (projects/be3/guides/blocks/content_types.md, "The stored form").
  A struct keeps the fields a newer build gave it (`#[schema(unknown)]`), or says why it need not.
  One that is signed, sealed or written again by a build that would drop them is
  `#[schema(gains_critical)]`: such a build then refuses it. One every build has to read, whatever a
  newer one put in it, is `#[schema(never_critical)]`.
- **What a new field says is checked as it is read**, never taken as checked when it was accepted:
  an older build keeps and passes on a field it does not know, and could not check it.
- **Keys and sealing.** Never change how an existing key is derived, a nonce
  is chosen or bytes are sealed. A new scheme needs a way to tell its data
  from the old, and the old stays readable.

Only builds of main write data that must outlive them. Two branches that each add a field to a
frozen type can give it the same id, so data a preview deployment or a dev server writes from
another branch may be misread later; it is thrown away, never kept.

## The tests

- **A `Schema` type.** `#[schema(frozen)]` adds the test itself: it checks the type against
  its descriptor and golden bytes recorded in the crate's `schema.frozen`. A document's record
  holds what each field reads as until it is set, as a field equal to that is not saved: changing it
  would change every old document that never set it.

The rest exist with zero instances:

- **Whole servers.** `projects/be3/crates/be-tool-frozen/src/snapshots/` holds zipped
  servers (a data directory and a backup of it, and what a device keeps that has
  work waiting to be sent), made by the `freeze` example
  (`src/freeze.rs`) from `scene.rs` (whose doc comment lists what is in it) and listed in
  `SNAPSHOTS` (src/snapshots.rs), which is empty. Its test serves each and
  reads it as the host and `be` do: signing in by emailed code, token and phrase,
  keys, names, content and history, contacts, the escrow chain, links,
  invitations, what the device kept, read with no connection and then sent, and
  restoring the backup. Another test makes one and checks it the same way, so both keep up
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
