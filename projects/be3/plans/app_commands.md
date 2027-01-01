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
- **An editor.** `be` runs a regular block stack instance (be-host-stack-instance, under be-root, as `be BLOCK host`
  does), and the stack opens the command on the block as it opens an editor: `opening-kind.block`, with no screens ever
  asked for. So it has every interface of `be3:app` that an editor has. It reads and edits any block the account may,
  creates, moves, renames and deletes, searches, follows a block, and reaches the hosts in its manifest's `network`.

Nothing is added to `be3:app` or `be3:block-type`.

It is a module of its own, `NAME_commands.wasm`, which the manifest names and the app's `app()` in BUCK builds and
stages, as it does a type module. It links the base library alone (projects/be3/guides/app_libraries.md), which has
be-sdk's editors without a UI framework. Bundles stage it only for `be` to download: be-host never loads it, so neither
its page nor the modules the page fetches grow. The code is a crate beside the type's (be-command-text,
be-command-database).

be-sdk gets `be_sdk::commands!(run)`, where `run` is `async fn(Editor, Vec<String>) -> Result<(), String>`. It is
library code over what is above. An opening names an editor of the app: a command's names the one the app edits that
type with, and `commands!` takes whichever it is, as it has one thing to run. It counts as unseen, as be-sdk counts a
host component (`editor_session.rs`). It runs `run` once the editor opens, waits until the stack has answered every edit
it sent, and exits 0, or prints `be: ` and the error on standard error and exits 1. An app may exit with any other code
itself. Beside it is `Arguments`, which takes flags out by name and refuses what is left over, so that every app's
errors read alike.

## The added surface

All of it, with what can't be done without each part:

| added | where | without it |
|---|---|---|
| `commands`: a module, the types it works on, a text of help | the manifest | `be` could not know which program a block has, nor `be help` what it takes, but by running every app |
| `Grant::Process`, with nothing in it | `be3:sandbox` | an instance has no arguments and an empty standard input, and its standard output is dropped |
| the role `command { block }` beside `host` and `exporter` | `be3:stack`'s `HeadlessRole` | the root would not know to spawn the command's module |
| a task that names a block to run the command of, beside the one to host | `be3:stack`, `be` to the root to the stack | `be` could ask its root only to host |

An app sees only the first: the rest is between `be`, its root and the stack. Apart from these one header, `be3-post`,
is added between be-block-client and the server ("Reaching the server"). It is no part of any protocol a guest speaks.

`Grant::Process` hands an instance the standard streams of the process its host runs in, and the arguments `be` gave its
host as it started it, so these cross no protocol. They are a field of their own in be-host-root's `RootStart`, beside
`arguments`, which are the root's. Only `be` gives any, and every other host refuses the grant, a browser too. The host
sees the program's exit itself, in `proc_exit`, so `be` takes the code from there and nothing carries it.

## What the manifest says

```json
"commands": {
  "module": "database_commands.wasm",
  "on": ["database", "view"],
  "help": "A database, or a view of one:\n  rows [FILTER]...   Its rows; FILTER is FIELD=VALUE, ..."
}
```

`on` has names of the app's own `block_types`. `help` is printed as it is, and no module starts for it: `be help` prints
`be`'s own commands and then each app's text, and where the apps cannot be read its own alone and why. `be TARGET help`
and `be help TARGET` print `be`'s verbs for that block and its app's text.

`be`'s own verbs come first. Anything else typed after a TARGET goes to the program untouched, and the program says what
it doesn't know. So:

- `be TARGET` runs it with no arguments. A block of a type without commands lists its children, as now.
- `be BE-7K3Q2M ARGS` runs the database's with `BE-7K3Q2M ARGS`, and the program tells an id from a verb. The target is
  then a row and no block, so none of `be`'s verbs applies: `be BE-7K3Q2M delete` deletes the row.
- A verb of an app with the name of one of `be`'s is never reached. adding_an_app.md says so, and nothing checks it.

## How `be` runs one

`be` signs in and finds the target with its own connection, as now. Then it starts be-root in the background with the
task (`Hosting`, generalized: the same loop, which ends when the program does), and leaves the process's streams to the
program.

- **Arguments** are all that was typed after the TARGET, `--json` among them. What stands before the TARGET is `be`'s.
- **Standard input and files.** A command reads standard input, and `-` for a TEXT means it, as now. It opens no files:
  the shell does, `be Issues import < issues.csv`.
- **Output** is the program's own, as it prints it, so one that follows a block prints as it goes.
- **The end.** Once the program exits, the root has the stack send what is left, and stops it once the server took
  everything or took nothing more for 15 seconds, which it follows through `be3:stack`'s `saving`. Then `be` exits with
  the program's code. If an edit was lost or not sent it exits 1 and says that the command did not finish, that some of
  its edits may have been made, and to read the block before trying again. A program that stopped without exiting fails
  with the app's name and why.
- **Ctrl-C** ends it as it ends `be BLOCK host`.
- **The command is no open editor to the stack's `Hosts`**, as a preview is none: `be` must not start to host a game's
  world because a command reads it.
- **Nobody is there to ask.** What an editor asks of a person (a file to pick, a dialog) is answered as cancelled, as it
  is for a host component.

An account that may only view is refused where the program tries to edit, as an editor is. What an instance may do is
otherwise not limited: permissions come with the security work, for commands as for everything.

**Where the stack keeps its data.** In a new directory for each command, among the system's temporary files, removed at
the end. So any number of `be` run at once, and an edit that was not sent is never sent later: a command that failed may
be run again, by an agent at once, and its edit would then be made twice. Each command reads the graph anew, and fetches
the objects it reads, which `be` keeps in its cache today. If step 2 finds that this is what makes one slow, it proposes
a cache, with the numbers.

### Reaching the server

A cloud environment's proxy refuses websockets, and a guest speaks only websockets. The stack's instance stays as it is:
`be`, its host, gives it a network (`be_wasm_capabilities_api::host::Net`) whose sockets to the account's server carry
their messages as HTTP posts to `/api/be/http`, through be-block-client's own transport. Every command uses posts, as
every command does today.

`be` has signed in over posts by then, and makes the task from that connection: `host_task` opens a websocket of its own
today. Where the credentials are `"authentication": "proxy"` nobody here holds a token, and the task's is empty: the
stack then signs in with `Credentials::Header`, which the proxy fills in on the posts, where it always sends a token
now.

A live stack hears things it did not ask for: the edits of others, and where its own were ordered. The server hands
those over only as it answers the next post, so a stack with nothing to send would wait for good. So an empty post is
held: it is answered once there is something to say, once another post of the session comes, once the session ends, or
after 20 seconds. The client keeps one out whenever it has nothing to send, and sends what comes meanwhile on a second
connection, as its first is busy with the held post. The server lets go of the session's lock while it holds one
(`http.rs`'s `answer`), since the next post, `revoke_invalid` and `close_all` wait for that lock and `sweep` passes over
a session that has it. That is a real long poll, with no timer asking again and again. No call is added for it: an empty
post is one the route takes already.

What the server says stays in order though two answers may cross. Each post of a session has its number in `be3-post`.
At most two are out, the held one and one with frames after it. The server takes frames for an answer only for a post
with no later one before it: one that comes after a later one is answered at once, with nothing. So the answers hold the
frames in the order of the numbers, the client reads them in that order, and it never waits for a held post whose
successor the server has. Without the number the server could not tell a post that was overtaken from a new one.

### How long it takes

Measured with be-tool-cli's own test of `be BLOCK host`, which is the same path (root, stack instance, a component that
edits), in a release build, with 4 cores and the server on the same machine:

| | cold process | again in the same process |
|---|---|---|
| root started | 0.34 s | 0.12 s |
| component running | 0.87 s | 0.63 s |
| its edit made | 1.02 s | |
| all stopped | +0.07 s | 0.70 s |

So a command costs about 1.1 seconds beside the network's round trips, where `be` now starts only type modules.
Accepted: it is the price of a regular stack. `be`'s own verbs (`ls`, `move`, `download`, …) pay none of it, as they
keep to their own connection.

A deployed `be` also downloads what it runs once a release: the root, the stack's instance, and the base and beui
libraries, 112 MB (36 MB with gzip), and then the app's two modules. Of that the root and beui, which `be` needs only to
spawn the stack and the command, are 63 MB and the 0.34 seconds. be-sdk-root links no UI framework, so a root without
one is possible. It isn't in the steps, as it would be a second root to keep: it is what to do if step 2 finds the
download or the start too slow in a cloud environment, where every session starts with an empty cache.

## The two apps

**Text** (be-command-text): `cat` (also with no arguments), `write TEXT` and `append TEXT`, on the live content, so a
write merges with the edits of others as an editor's does. The crate is also a library, whose `run_on(editor, block,
arguments)` works on any block of text through `editor.content(block)`. Its own `run` calls it with `editor.block_id()`.

**Database** (be-command-database): `rows`, `new`, `fields`, `option`, `add-column`, `import`, `pull-request`, `setup`,
and a row's verbs after its id. `rows` is also what no arguments do. It reads other databases by following them, finds a
block by name in the graph, and registers its prefix in the workspace's `PrefixRegistry`, all as its editor does.

**A row's page** is a text block. `ID page ARGS` calls be-command-text's `run_on` with the page and `ARGS`, so `cat`,
`write`, `append` and whatever it gets later work with no copy of them, and no call from one app to another is needed.
An app's modules ship with the release they were built in, so the two don't drift apart. The page is made first when
what follows edits. With no page `cat` and the bare `page` print nothing, as now. `ID --json` has the page's text in
`body`. `new --body` and `import` write a new page through be-type-text, as the database's editor already does.

## What stays in `be`

Signing in, `whoami`, `ls`, `info`, finding a target, `new`, `edit`, `move`, `delete`, `download`, `upload`, `sync`,
`host` and `help`: they are the same for every type, or need the account, the disk or another program. And terminal-host
(projects/be3/plans/deferred/terminal_host_in_its_app.md).

They keep `be`'s own connection, so of its code: `session.rs` stays, with `host_task` for both tasks. The
general part of `tracker.rs` stays (finding, listing, moving, deleting, plain files). `replica.rs`, a live session by
hand, stays for terminal-host alone. Everything that reads or writes a database's or a text's content goes.

For them to know no type:

- **`edit`** opens the person's editor, which a wasm program cannot start. It becomes a verb of any block whose plain
  file is text: it reads that file, runs the editor, merges by lines with what changed meanwhile and has the block's
  type take it back (`Change::FromFile`). That is the code there now, without the text block named in it.
- **Finding a row.** The registry of prefixes is the block stack's, and maps a prefix to blocks. `looks_like_row` moves
  beside it, in be-block. `be` finds the block, and its program gets the id as its first argument. This adds no other
  way to resolve one (projects/be3/decisions/database_prefixes_resolve_only_through_the_prefix_registry.md). `be` still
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

## Builds

Nothing of a command is compiled into `be`, so it runs commands it was not built with like any other, from what the
manifest says. A deployed `be` reads the manifests and modules of its own release by hash, and the server refuses a `be`
of another build, so the two differ only where somebody stages other apps beside a `be`. Then, as in be-host:

- a manifest with something this build does not know is skipped and reported (`be_tool_cli::apps::found`), and its
  blocks still take `be`'s own verbs;
- a module whose protocol differs is refused as it opens, and the command fails naming the app.

Nothing here has a version or is frozen. `:dev` stages every app's commands module, and `:terminal-host` none.

## Lines

Estimates from reading, without tests. be-tool-cli's `src` goes from 6,030 to about 4,300.

| | lines |
|---|---|
| Out of be-tool-cli: of `tracker.rs` | 1,500 of 2,032 |
| of `cli.rs` (verbs, row printing, pull requests, usage, flags) | 480 of 959 |
| `csv.rs`, and of `prefixes.rs` | 70 |
| Into be-tool-cli: running a command, help from the manifests, `new`, the network over posts | 320 |
| be-command-database | 1,750 |
| be-command-text | 70 |
| be-sdk: `commands!`, `Arguments` | 180 |
| The grant, the task and the role (`be3:sandbox`, `be3:stack`, be-root, be-host-blocks, be-host-stack) | 200 |
| be-server and be-block-client: the held post and the order | 140 |
| be-sdk-manifest, the two manifests and BUCK | 120 |

So about 2,050 go and 2,780 come: the repository grows by some 730 lines. Of the 2,780, the two apps' commands are 1,820
and some 960 serve any app's.

## Steps

Each updates projects/be3/guides/tracker.md, apps/runtime.md ("Headless") and adding_an_app.md where it makes them
wrong, and `USAGE`. Each verb leaves `be` in the step its app gets it. The tests of be-tool-cli that call a `Tracker`
method that leaves run the command line instead, against a real server, and keep what they check.

### 1. A held post

The server holds an empty post and the client keeps one out, as above (`http.rs` of both; guides/blocks/server.md and
client.md). Nothing else changes: what `be` does today sends as it did.

Tests: a client over posts hears another's edit with nothing to send; a held post gives way to one with frames; one held
for 20 seconds of the test's clock is answered empty, and its session goes on; a session revoked while its post is held
ends at once; frames come in their order where the held post's answer is read after the next one's, and where the held
post reaches the server after the next one, which waits for nothing.

### 2. Commands, and the text block's

Depends on: step 1.

The manifest's `commands`, `Grant::Process`, the task and its role, the network over posts, `be_sdk::commands!` and
`Arguments`, help from the manifests, and be-command-text with its `run_on`. `edit` becomes `be`'s for any type. `be ROW
page VERB` stays as it is, built in, until step 5.

Its report says how long `be TEXT cat` takes from a cloud environment against the deployed server's build, first and
again, how much of that was reading the graph and fetching objects, and what it downloaded.

Tests: a command of a type `be` does not link runs, its help is printed with no module started, and its exit code is
`be`'s; it gets what was typed untouched, and standard input; one edits a block of another app's type; one runs where
websockets are refused; one runs behind a proxy that fills in the credentials, with no token here; two run at once; one
whose server went away fails, and its edit is never sent; an edit the server refuses fails `be`; one on a hosted block
does not host it; a module that stops is named; be-host refuses `Grant::Process`.

### 3. `be`'s own verbs know no type

Moving, deleting, `ls` and prefixes as above, and `looks_like_row` in be-block. `row_pages` and `refuse_row_page` go.

Tests: a page deleted or moved with `be` leaves its row without one; an uploaded database is found by its prefix,
without `be` decoding it.

### 4. The database's fields

Depends on: step 2.

be-command-database with `fields`, `option` and `add-column`. Reading a database with its inverse columns (`load`, 40
lines) is in both places until step 5. What `be` still has built in comes first as its own verbs do, `be DATABASE` alone
among it.

Tests: a relation made by a database's name links to it, and named through a view of it too; `fields` of a database says
which others link to it. What `a_choice_option_takes_a_colour_an_icon_and_closes_rows` checks holds.

### 5. The database's rows

Depends on: steps 3 and 4.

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