# Apps provide their `be` commands

Depends on: none.

The commands that work on a block come from the app its type belongs to, not from `be`
(projects/be3/VISION.md, section 4): a program of the app's that is also an editor nobody sees
(projects/be3/guides/adding_an_app.md, Commands; projects/be3/guides/apps/runtime.md, Headless). The text block's do.
The database's are still built into be-tool-cli, about 2,000 lines of it. At the end:

- `be` knows no block type but the block stack's own and, for terminal-host, be-type-terminal.
- An app added later brings its commands with it. Nothing in `be` changes.
- A command reaches the whole block stack, as the app's editors do, with the account's own rights.
- What people type stays, but for what "What people type" lists.

## How long a command takes

`be TEXT cat`, built for release on a cloud environment of 4 cores, against a server of the same build beside it and
again with each answer held back 160 ms, as the deployed server's first byte takes from there; its organization held
one block:

| | beside | 160 ms away |
| --- | --- | --- |
| `be` signs in and finds the block | 0.03 s | 2.3 s |
| The root and its block stack start | 0.7 s | 0.7 s |
| The stack signs in | 0.1 s | 2.0 s |
| It reads the graph | 0.03 s | 0.4 s |
| The component starts | 0.2 s | 0.2 s |
| It fetches the block's objects, with its type module's start | 0.2 s | 0.7 s |
| All | 1.5 s | 6.4 s |

The first command of a release takes 0.8 s more beside its mirror, compiling what it downloaded: 121 MB (39 MB with
gzip, which `be` does not ask for), of which the app's two modules are 6 MB. From our CDN the download adds about 4 s
there, at the 27 MB/s one file of it came at.

So a cache of the graph and the objects, which could save 1.1 s of the 6.4 s, is not what makes one quick: signing in
twice, each time a dozen answers waited for one after another, takes 4.3 s. A root that links no UI framework could
save at most part of the 0.7 s, and some of the download.

## The database app

**Database** (be-command-database): `rows`, `new`, `fields`, `option`, `add-column`, `import`, `pull-request`, `setup`,
and a row's verbs after its id. `rows` is also what no arguments do. It reads other databases by following them, finds a
block by name in the graph, and registers its prefix in the workspace's `PrefixRegistry`, all as its editor does.

**A row's page** is a text block. `ID page ARGS` calls be-command-text's `run_on` with the page and `ARGS`, so `cat`,
`write`, `append` and whatever it gets later work with no copy of them, and no call from one app to another is needed.
An app's modules ship with the release they were built in, so the two don't drift apart. The page is made first when
what follows edits. With no page `cat` and the bare `page` print nothing, as now. `ID --json` has the page's text in
`body`. `new --body` and `import` write a new page through be-type-text, as the database's editor already does.

`be BE-7K3Q2M ARGS` runs the database's with `BE-7K3Q2M ARGS`, and the program tells an id from a verb. The target is
then a row and no block, so none of `be`'s verbs applies: `be BE-7K3Q2M delete` deletes the row.

## What stays in `be`

Signing in, `whoami`, `ls`, `info`, finding a target, `new`, `edit`, `move`, `delete`, `download`, `upload`, `sync`,
`host` and `help`: they are the same for every type, or need the account, the disk or another program. And terminal-host
(projects/be3/plans/deferred/terminal_host_in_its_app.md).

They keep `be`'s own connection, so of its code: `session.rs` stays. The
general part of `tracker.rs` stays (finding, listing, moving, deleting, plain files). `replica.rs`, a live session by
hand, stays for terminal-host alone. Everything that reads or writes a database's or a text's content goes.

For them to know no type:

- **Finding a row.** `be` finds the block through the registry of prefixes, and its program gets the id as its first
  argument. This adds no other way to resolve one
  (projects/be3/decisions/database_prefixes_resolve_only_through_the_prefix_registry.md).
- **`be new TYPE NAME [--in TARGET]`** takes the place of `new-database`. TYPE is the name `ls` prints, or the type's id
  where two apps use one name. It makes the block with its type's blank content, and no more. What a database needs
  beside is a command of its own, run next: `setup [--prefix BE]` adds what is missing of a list view, a Title field and
  the prefix, so it may be run again.

## What people type

| now | then |
|---|---|
| `be new-database Issues --prefix BE` | `be new database Issues`, then `be Issues setup --prefix BE` |
| `be Issues row BE-7K3Q2M ...` | `be Issues BE-7K3Q2M ...`, or `be BE-7K3Q2M ...` as now |
| `be --json Issues rows` | `be Issues rows --json`, which works now too |
| `be Issues import issues.csv` | `be Issues import < issues.csv` |
| `be Issues pull-request EVENT-FILE`, with three environment variables | `be Issues pull-request [--field Status] [--review "In review"] [--done STATUS] < EVENT-FILE` |
| `be BE-7K3Q2M page edit`, `page info`, `page download` | `be $(be BE-7K3Q2M page id) edit`, … |

`page id` prints the page's full id, or fails with how to make one. The three verbs are `be`'s own, and work on the page
as on any block.

## Lines

Estimates from reading, without tests.

| | lines |
|---|---|
| Out of be-tool-cli: of `tracker.rs` | 1,500 |
| of `cli.rs` (verbs, row printing, pull requests, usage, flags) | 430 |
| `csv.rs`, and of `prefixes.rs` | 70 |
| Into be-tool-cli: `new` | 50 |
| be-command-database | 1,750 |

## Steps

Each updates projects/be3/guides/tracker.md, apps/runtime.md ("Headless") and adding_an_app.md where it makes them
wrong, and `USAGE`. Each verb leaves `be` in the step its app gets it. The tests of be-tool-cli that call a `Tracker`
method that leaves run the command line instead, against a real server, and keep what they check.

### 4. The database's fields

be-command-database with `fields`, `option` and `add-column`. Reading a database with its inverse columns (`load`, 40
lines) is in both places until step 5. What `be` still has built in comes first as its own verbs do, `be DATABASE` alone
among it.

Tests: a relation made by a database's name links to it, and named through a view of it too; `fields` of a database says
which others link to it. What `a_choice_option_takes_a_colour_an_icon_and_closes_rows` checks holds.

### 5. The database's rows

Depends on: step 4.

`rows`, `new`, `import` and a row's verbs after its id, so `be ID` too. `pull-request` stays in `be` until step 6, with
what it uses of `tracker.rs` (`show`, `update`, `closed_option` and reading the prefix).

An import looks titles and old ids up in maps. Today it goes through every row for each cell.

Tests: a CSV of 5,000 rows that link to each other imports; `ID --json` has the page's text as a plain string in `body`;
`page cat` of a row with no page makes none, and `page append` makes it; two that append to one page at once both stay.

### 6. Pull requests, `be new`, and the dependencies go

Depends on: step 5.

- `pull-request` in the database app, which reads the event with serde_json, and what it used of `tracker.rs` goes. Its
  options take the place of `BE3_STATUS_FIELD`, `BE3_REVIEW_STATUS` and `BE3_DONE_STATUS`, as a wasm program here has no
  environment, and `.github/workflows/tracker.yml` passes those the repository has set. GitHub takes that file from the
  pull request's merge with main, while `be` is always the live one. So the new file fails against the old `be` from the
  moment this step's pull request opens until its deploy: rerun what failed then. A pull request whose merge is still
  from before the step runs the old file after the deploy, which names the event's file as an argument: that fails too,
  and its rows are moved by hand or by rerunning it once its merge is newer.
- `be new` in place of `new-database`, with the database's `setup`. Tests: a database made and set up so has a list
  view, a Title field and its prefix; `setup` run again changes nothing.
- be-tool-cli no longer depends on be-type-database, be-type-text or be-sdk-ui-database, but for its tests. A test holds
  it to no be-type-* crate but be-type-terminal, reading its Cargo.toml.

The plan then goes, with what its guides do not say of why a command is a program and an editor as a decision.

## Rejected

- **An interface for commands**, with calls of its own to read, write, create and trash. It would be a second way to do
  what an editor does, and would limit a command to what it foresaw.
- **In the type module.** It is a pure guest, with no clock, and the stack does not serve it `be3:app`. be-host would
  download the commands with it.
- **In the app's own wasm**, as a host component is. The page would download the commands with every editor, and a
  command would load the app's whole UI.
- **A call that runs another app's command, or `be`'s own.** The one use, a row's page, is a Rust function away.
- **A call that opens the person's editor, and one that reads a file.** `edit` is the same for every type, so `be` has
  it once; the shell opens files.
- **A list of commands in the manifest**, with usage `be` prints or parses, or what each may do. `FIELD+=VALUE` and CSV
  need the app's own parsing anyway, so there would be two, and a text says as much to a reader.
- **Structured output that `be` prints as text or JSON.** A program prints what it likes.
- **`be`'s own verbs through the stack's instance too.** They would all take a second longer, and need nothing of it.