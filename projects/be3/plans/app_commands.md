# Apps provide their `be` commands

Depends on: none.

The commands that work on a block come from the app its type belongs to, not from `be`
(projects/be3/VISION.md, section 4). Today be-tool-cli has the text block's and the database's built in: of its 6,030
lines about 2,000 are the database's. At the end:

- `be` knows no block type but the block stack's own and, for terminal-host, be-type-terminal.
- An app added later brings its commands with it. Nothing in `be` changes.
- A command reaches the whole block stack, as the app's editors do, with the account's own rights.
- What people type stays, but for what "What people type" lists.

## What a command is

An ordinary wasm program that is also an editor nobody sees:

- **A program.** It has arguments, standard input, output and error, and an exit code, all through WASI, which Rust's
  `std::env::args`, `std::io` and `std::process::exit` already use.
- **An editor.** `be` runs a regular block stack instance (be-host-stack-instance, under be-root, as `be BLOCK host` does),
  and the stack opens the command on the block as it opens an editor: `opening-kind.block`, with no screens ever asked
  for. So it has every interface of `be3:app` that an editor has. It reads and edits any block the account may, creates,
  moves, renames and deletes, searches, follows a block, and reaches the hosts in its manifest's `network`.

Nothing is added to `be3:app` or `be3:block-type`.

It is a module of its own, `NAME_commands.wasm`, which the manifest names and the app's `app()` in BUCK builds and stages,
as it does a type module. It links the base library alone (projects/be3/guides/app_libraries.md), which has be-sdk's
editors without a UI framework. Bundles stage it only for `be` to download: be-host never loads it, so neither its page
nor the modules the page fetches grow. The code is a crate beside the type's (be-command-text, be-command-database).

be-sdk gets `be_sdk::commands!(run)`, where `run` is `async fn(Editor, Vec<String>) -> Result<(), String>`. It is library
code over what is above. An opening names an editor of the app: a command's names the one the app edits that type with, and
`commands!` takes whichever it is, as it has one thing to run. It counts as unseen, as be-sdk counts a host component
(`editor_session.rs`). It runs `run` once the editor opens, waits until the stack has answered every edit it sent, and
exits 0, or prints `be: ` and the error on standard error and exits 1. An app may exit with any other code itself. Beside
it is `Arguments`, which takes flags out by name and refuses what is left over, so that every app's errors read alike.

## The added surface

All of it, with what can't be done without each part:

| added | where | without it |
|---|---|---|
| `commands`: the module's file, and the list (below) | the manifest | `be help` would have to run every app, and `be` could not know which app has a verb |
| `Grant::Process(arguments)` | `be3:sandbox` | an instance's WASI has no arguments and an empty standard input, and drops its standard output |
| the role `command { block, arguments }` beside `host` and `exporter` | `be3:stack`'s `HeadlessRole` | the root would not know to spawn the command's module, or with which arguments |
| `HostTask` becomes `Task`, whose `does` is `host` or `command { arguments, edits }` | `be3:stack`, `be` to the root to the stack | `be` could ask its root only to host |

An app sees only the first: the rest is between `be`, its root and the stack. There is no call and no type for a command
to use that an editor has not.

`Grant::Process` hands an instance the standard streams of the process its host runs in. The host offers it to its root
as it starts it (be-host-root's `RootStart`), only `be` does, and every other host refuses it, a browser too. The host
sees the program's exit itself, in `proc_exit`, so `be` takes the code from there and nothing carries it.

## What the manifest says

```json
"commands": {
  "module": "database_commands.wasm",
  "list": [
    {"name": "rows", "on": ["database", "view"], "bare": true, "usage": "[FILTER]...",
     "says": "Its rows; FILTER is FIELD=VALUE, FIELD!=VALUE or FIELD~TEXT"},
    {"name": "row", "on": ["database", "view"], "by_id": true, "edits": true, "usage": "ID [VERB]", "says": "..."},
    {"name": "create", "on": ["database"], "makes": true, "edits": true, "usage": "[--prefix BE]", "says": "..."}
  ]
}
```

- `on`: the types of this app it works on, by their names in `block_types`.
- `usage` and `says`: what help prints, in the list's order. `says` may have several lines, as `row`'s own verbs need.
- `bare`: what `be TARGET` alone runs. At most one for a type.
- `by_id`: what `be BE-7K3Q2M ARGS` runs, as `be DATABASE row BE-7K3Q2M ARGS`. At most one for a type.
- `makes`: what `be new` runs on a block it has just made (below), and nothing else does: `be` refuses it on a block that
  is there, and help shows it under `be new`. At most one for a type.
- `edits`: a hint that it may change something, which help says. A command without it gets a stack that only reads
  (below). It limits nothing else: one with it edits whatever the account may, and one run by an account that may only
  view is refused where it tries to edit, as an editor is.

be-sdk-manifest refuses a command that names no type of the app, one named twice for a type, and one with the name of a
verb of `be`'s own that follows a TARGET: `ls`, `info`, `edit`, `move`, `delete`, `download`, `sync`, `host`,
`terminal-host` and `help`. That list is in be-sdk-manifest, and `be` takes those verbs from it. The words that come first
(`new`, `upload`, `whoami`) are free, as the database's own `new` needs. A verb `be` gets later may take a name some app
already uses: that app's manifest is then refused with the reason, as any bad manifest is.

Only manifests are read for help, and no module starts:

- `be help` prints `be`'s own commands, then each app's by type. Where the apps cannot be read it prints its own and why.
- `be TARGET help` and `be help TARGET` print what that block takes.
- `be TARGET` of a type with no `bare` command lists its children, as now, and under them the verbs it takes.

## How `be` runs one

`be` signs in and finds the target with its own connection, as now. Then it starts be-root in the background with the task
(`Hosting`, generalized: the same loop, which ends when the program does), and leaves the process's streams to the program.

- **Arguments** are the command's name, then what was typed after it, untouched. `--json` is one of them: where it comes
  before the command's name, `be` hands it on at the end.
- **Standard input and files.** A command reads standard input, and `-` for a TEXT means it, as now. It opens no files:
  the shell does, `be Issues import < issues.csv`.
- **Output** is the program's own, as it prints it, so one that follows a block prints as it goes.
- **The end.** Once the program exits, the root has the stack send what is left, and stops it once the server took
  everything or took nothing more for 15 seconds, which it follows through `be3:stack`'s `saving`. Then `be` exits with the program's code. If an edit was lost or not sent it
  drops it (below), exits 1 and says that the command did not finish, that some of its edits may have been made, and to
  read the block before trying again. A program that stopped without exiting fails with the app's name and why.
- **Ctrl-C** ends it as it ends `be BLOCK host`.
- **The command is no open editor to the stack's `Hosts`**, as a preview is none: `be` must not start to host a game's
  world because a command reads it.
- **Nobody is there to ask.** What an editor asks of a person (a file to pick, a dialog) is answered as cancelled, as it
  is for a host component.

**Only reading.** For a task whose `edits` is false every block's access is at most View, in both places where a simulated
access is applied (be-host-stack's `access`, and `app_graph.rs`, which editors are told from), and be-host-blocks'
`Serving` refuses the calls that make, move, define, share
or delete. So it is enforced in the stack, whatever the command asks.

**Where the stack keeps its data.** One stack may use a directory at a time (`hold_host_data`), and several agents run
`be` at once. A command takes the first of `cache/command/ORGANIZATION/ACCOUNT/0`, `1`, … that no other holds. It finds
there the graph and the objects an earlier one read.

No edit ever waits in one. A command that failed may be run again, by an agent at once, so an edit it left behind and sent
later would be made twice, or by an unrelated command. So `be` deletes the directory of a command that ended with an edit
unsent. It writes the file `ended` in one that ended with none and removes it as it takes the directory, so it also
deletes one found without it, whose `be` was killed. What is lost with a directory is a cache and the edits of a command that
did not say it succeeded. The lock file lies beside the directory, never in it: deleted with it, two `be` could each lock
a file of that name. And what the stack says is unsent is always this command's own.

### Reaching the server

A cloud environment's proxy refuses websockets, and a guest speaks only websockets. The stack's instance stays as it is:
`be`, its host, gives it a network (`be_wasm_capabilities_api::host::Net`) whose sockets to the account's server carry
their messages as HTTP posts to `/api/be/http`, through be-block-client's own transport. Every command uses posts, as
every command does today.

A live stack hears things it did not ask for: the edits of others, and where its own were ordered. The server hands those
over only as it answers the next post, so a stack with nothing to send would wait for good. So an empty post is held: it
is answered once there is something to say, once another post of the session comes, once the session ends, or after 20
seconds. The client keeps one out whenever it has nothing to send, and sends what comes meanwhile on a second connection,
as its first is busy with the held post. The server lets go of the session's lock while it holds one (`http.rs`'s
`answer`), since the next post, `revoke_invalid` and `close_all` wait for that lock and `sweep` passes over a session
that has it. That is a real long poll, with no timer asking again and again.

### How long it takes

Measured with be-tool-cli's own test of `be BLOCK host`, which is the same path (root, stack instance, a component that
edits), in a release build, with 4 cores and the server on the same machine:

| | cold process | again in the same process |
|---|---|---|
| root started | 0.34 s | 0.12 s |
| component running | 0.87 s | 0.63 s |
| its edit made | 1.02 s | |
| all stopped | +0.07 s | 0.70 s |

So a command costs about 1.1 seconds beside the network's round trips, where `be` now starts only type modules. Accepted:
it is the price of a regular stack. `be`'s own verbs (`ls`, `move`, `download`, …) pay none of it, as they keep to their
own connection.

A deployed `be` also downloads what it runs once a release: the root, the stack's instance, and the base and beui
libraries, 112 MB (36 MB with gzip), and then the app's two modules. Of that the root and beui, which `be` needs only to
spawn the stack and the command, are 63 MB and the 0.34 seconds. be-sdk-root links no UI framework, so a root without one
is possible. It isn't in the steps, as it would be a second root to keep: it is what to do if step 2 finds the download or
the start too slow in a cloud environment, where every session starts with an empty cache.

## The two apps

**Text** (be-command-text): `cat` (bare), `write TEXT` and `append TEXT`, on the live content, so a write merges with the
edits of others as an editor's does. The crate is also a library, whose `run_on(editor, block, arguments)` works on any
block of text through `editor.content(block)`. Its own `run` calls it with `editor.block_id()`.

**Database** (be-command-database): `rows`, `new`, `fields`, `option`, `add-column`, `import`, `pull-request`, `create`, and
`row` with its verbs. It reads other databases by following them, finds a block by name in the graph, and registers its
prefix in the workspace's `PrefixRegistry`, all as its editor does.

**A row's page** is a text block. `row ID page ARGS` calls be-command-text's `run_on` with the page and `ARGS`, so `cat`, `write`, `append` and whatever it gets later work with no copy of them, and no call from one app to another
is needed. An app's modules ship with the release they were built in, so the two don't drift apart. The page is made first
when what follows edits. With no page `cat` and the bare `page` print nothing, as now. `row ID --json` has the page's text
in `body`. `new --body` and `import` write a new page through be-type-text, as the database's editor already does.

## What stays in `be`

Signing in, `whoami`, `ls`, `info`, finding a target, `new`, `edit`, `move`, `delete`, `download`, `upload`, `sync`, `host`
and `help`: they are the same for every type, or need the account, the disk or another program. And terminal-host
(projects/be3/plans/deferred/terminal_host_in_its_app.md).

They keep `be`'s own connection, so of its code: `session.rs` stays, with the account of `host_task` for both tasks. The
general part of `tracker.rs` stays (finding, listing, moving, deleting, plain files). `replica.rs`, a live session by hand,
stays for terminal-host alone. Everything that reads or writes a database's or a text's content goes.

For them to know no type:

- **`edit`** opens the person's editor, which a wasm program cannot start. It becomes a verb of any block whose plain file
  is text: it reads that file, runs the editor, merges by lines with what changed meanwhile and has the block's type take
  it back (`Change::FromFile`). That is the code there now, without the text block named in it.
- **Finding a row.** The registry of prefixes is the block stack's, and maps a prefix to blocks. `looks_like_row` moves
  beside it, in be-block. `be` finds the block, and its type's `by_id` command gets the id. This adds no other way to
  resolve one (projects/be3/decisions/database_prefixes_resolve_only_through_the_prefix_registry.md). `be` still
  registers the databases it uploads or moves, by the prefix their metadata has (`ROW_PREFIX`).
- **Moving and deleting** tell the parent's type with `Change::Child`, whatever it is; today `be` does it for folders
  alone and refuses a row's page. The database already answers: the row lets go of its page, as in be-host. Where the
  parent's content names the block nowhere, `be` takes the block out itself. A type that cannot list a block is still
  refused as a place to move one into.
- **`ls`** lists a database's pages like any children, where it now counts them apart and leaves them out of `--json`.
  That is long for a database of thousands, which is accepted: `be Issues` prints its rows, and only `be Issues ls` its
  children. To stay one request a level, `ls` counts what is inside only the blocks whose type takes children people add
  (`adds_children`), so what is inside a page or a database is no longer counted. It prints the prefix of any block that
  has one.
- **`be new TYPE NAME [--in TARGET] [ARGUMENTS]`** takes the place of `new-database`. TYPE is the name `ls` prints, or the
  type's id where two apps use one name. It makes the block with its type's blank content, and where the type has a command
  that `makes` runs it with the rest of the arguments before the parent lists the block. If that fails the block goes to
  Recently Deleted and `be` fails. A database's gives it a list view, a Title field and its prefix.

## What people type

| now | then |
|---|---|
| `be new-database Issues --prefix BE` | `be new database Issues --prefix BE` |
| `be Issues import issues.csv` | `be Issues import < issues.csv` |
| `be Issues pull-request EVENT-FILE`, with three environment variables | `be Issues pull-request [--field Status] [--review "In review"] [--done STATUS] < EVENT-FILE` |
| `be BE-7K3Q2M page edit`, `page info`, `page download` | `be $(be BE-7K3Q2M page id) edit`, … |

`page id` prints the page's full id, or fails with how to make one. The three verbs are `be`'s own, and work on the page as
on any block.

## Builds

Nothing of a command is compiled into `be`, so it runs commands it was not built with like any other, from what the
manifest says. A deployed `be` reads the manifests and modules of its own release by hash, and the server refuses a `be` of
another build, so the two differ only where somebody stages other apps beside a `be`. Then, as in be-host:

- a manifest with something this build does not know is skipped and reported (`be_tool_cli::apps::found`), and its
  blocks still take `be`'s own verbs;
- a module whose protocol differs is refused as it opens, and the command fails naming the app.

Nothing here has a version or is frozen. `:dev` stages every app's commands module, and `:terminal-host` none.

## Lines

Estimates from reading, without tests. be-tool-cli's `src` goes from 6,030 to about 4,350.

| | lines |
|---|---|
| Out of be-tool-cli: of `tracker.rs` | 1,500 of 2,032 |
| of `cli.rs` (verbs, row printing, pull requests, usage, flags) | 480 of 959 |
| `csv.rs`, and of `prefixes.rs` | 70 |
| Into be-tool-cli: running a command, help from the manifests, `new`, the network over posts | 370 |
| be-command-database | 1,750 |
| be-command-text | 70 |
| be-sdk: `commands!`, `Arguments` | 180 |
| The grant, the task, the role and reading only (`be3:sandbox`, `be3:stack`, be-root, be-host-blocks, be-host-stack) | 290 |
| be-server and be-block-client: the held post | 100 |
| be-sdk-manifest, the two manifests and BUCK | 240 |

So about 2,050 go and 3,000 come: the repository grows by some 950 lines. Of the 3,000, the two apps'
commands are 1,820 and some 1,180 serve any app's.

## Steps

Each updates projects/be3/guides/tracker.md, apps/runtime.md ("Headless") and adding_an_app.md where it makes them wrong,
and `USAGE`. Each verb leaves `be` in the step its app gets it. The tests of be-tool-cli that call a `Tracker` method that
leaves run the command line instead, against a real server, and keep what they check.

### 1. A held post

The server holds an empty post and the client keeps one out, as above (`http.rs` of both; guides/blocks/server.md and
client.md). Nothing else changes: what `be` does today sends as it did.

Tests: a client over posts hears another's edit with nothing to send; a held post gives way to one with frames; one held
for 20 seconds of the test's clock is answered empty, and its session goes on; a session revoked while its post is held ends at once.

### 2. Commands, and the text block's

Depends on: step 1.

The manifest's `commands`, `Grant::Process`, the task and its role, a stack that only reads, the network over posts,
`be_sdk::commands!` and `Arguments`, help from the manifests, and be-command-text with its `run_on`. `edit` becomes `be`'s for any type. `be ROW
page VERB` stays as it is, built in, until step 5.

Its report says how long `be TEXT cat` takes from a cloud environment against the deployed server's build, first and again,
and what it downloaded.

Tests: a command of a type `be` does not link runs, is listed by help with no module started, and its exit code is
`be`'s; it reads standard input, and its output and error are not mixed; one without `edits` has a write, a creation and
a deletion refused; one edits a block of another app's type; one runs where websockets are refused; two at once each
get a directory; one whose server went away fails, and its edit is not sent by the next; a `be` that was killed leaves
nothing that the next sends; one on a hosted block does not host it; a module that stops is named; an edit the server refuses fails
`be`; a manifest that takes one of `be`'s verbs is refused; be-host refuses `Grant::Process`.

### 3. `be`'s own verbs know no type

Moving, deleting, `ls` and prefixes as above, and `looks_like_row` in be-block. `row_pages` and `refuse_row_page` go.

Tests: a page deleted or moved with `be` leaves its row without one; an uploaded database is found by its prefix, without
`be` decoding it.

### 4. The database's fields

Depends on: step 2.

be-command-database with `fields`, `option` and `add-column`. Reading a database with its inverse columns (`load`, 40 lines)
is in both places until step 5.

Tests: a relation made by a database's name links to it, and named through a view of it too; `fields` of a database says
which others link to it. What `a_choice_option_takes_a_colour_an_icon_and_closes_rows` checks holds.

### 5. The database's rows

Depends on: steps 3 and 4.

`rows`, `new`, `row` with all its verbs, and `import`, and `be ID` through `by_id`. `pull-request` stays in `be` for this step
and runs `row ID --json` and `row ID set`.

An import looks titles and old ids up in maps. Today it goes through every row for each cell.

Tests: a CSV of 5,000 rows that link to each other imports; `row ID --json` has the page's text as a plain string in
`body`; `page cat` of a row with no page makes none, and `page append` makes it; two that append to one page at once both
stay.

### 6. Pull requests, `be new`, and the dependencies go

Depends on: step 5.

- `pull-request` in the database app, which reads the event with serde_json. Its options take the place of
  `BE3_STATUS_FIELD`, `BE3_REVIEW_STATUS` and `BE3_DONE_STATUS`, as a wasm program here has no environment, and
  `.github/workflows/tracker.yml` passes those the repository has set.
  GitHub takes that file from the pull request's merge with main, while `be` is always the live one. So the new file
  fails against the old `be` from the moment this step's pull request opens until its deploy: rerun what failed then. A
  pull request whose merge is still from before the step runs the old file after the deploy, which names the event's file
  as an argument: that fails too, and its rows are moved by hand or by rerunning it once its merge is newer.
- `be new` in place of `new-database`, with the database's `create`. Tests: a database made so has its
  prefix and a Title field; a `create` that fails leaves the block in Recently Deleted and no parent listing it; `create`
  is refused on a database that is there.
- be-tool-cli no longer depends on be-type-database, be-type-text or be-sdk-ui-database, but for its tests. A test
  holds it to no be-type-* crate but be-type-terminal, reading its Cargo.toml.

The plan then goes, with what its guides do not say of why a command is a program and an editor as a decision.

## Rejected

- **An interface for commands**, with calls of its own to read, write, create and trash. It would be a second way to do
  what an editor does, and would limit a command to what it foresaw.
- **In the type module.** It is a pure guest, with no clock, and the stack does not serve it `be3:app`. be-host would
  download the commands with it.
- **In the app's own wasm**, as a host component is. The page would download the commands with every editor, and a command
  would load the app's whole UI.
- **A call that runs another app's command, or `be`'s own.** The one use, a row's page, is a Rust function away.
- **A call that opens the person's editor, and one that reads a file.** `edit` is the same for every type, so `be` has it
  once; the shell opens files.
- **Usage the host parses** (typed arguments in the manifest). `FIELD+=VALUE` and CSV need the app's own parsing anyway,
  so there would be two.
- **Structured output that `be` prints as text or JSON.** A program prints what it likes.
- **`be`'s own verbs through the stack's instance too.** They would all take a second longer, and need nothing of it.
