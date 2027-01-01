# Apps provide their `be` commands

Depends on: none.

The commands that work on a block come from the app its type belongs to, not from `be`
(projects/be3/VISION.md, section 4). Today be-tool-cli has the text block's and the database's built in: of its 6,030
lines about 2,200 are the database's. At the end:

- `be` knows no block type but the block stack's own and, for terminal-host, be-type-terminal.
- An app added later brings its commands in its manifest and its type module. Nothing in `be` changes.
- What people type stays, but for `new-database` and the settings of `pull-request`, and `ls` of a database lists the pages
  of its rows (below).

## Where a command lives

In the app's type module. `be` already runs it, pure and with no gpu, and finds it through its release
(projects/be3/guides/type_modules.md). It holds the types a command reads and edits, and an app without a type has no
block to work on. The code is `commands.rs` of the types crate, registered beside the types:
`be_block_types![TextContent { undo, file }; commands]`. be-host starts the same modules and never asks one for a command.

It makes the modules be-host downloads on the web larger. Steps 1 and 4 measure the release build's module before and
after, and say it in their reports.

## What the manifest says

`commands`, a list at the app's top, in the order help shows:

```json
"commands": [
  {"name": "rows", "on": ["database", "view"], "bare": true, "usage": "[FILTER]...",
   "says": "Its rows; FILTER is FIELD=VALUE, FIELD!=VALUE or FIELD~TEXT"},
  {"name": "row", "on": ["database", "view"], "by_id": true, "usage": "ID [VERB]", "says": "..."},
  {"name": "create", "on": ["database"], "makes": true, "usage": "[--prefix BE]", "says": "..."}
]
```

- `on`: the types of this app it works on, by their names in `block_types`.
- `usage` and `says`: what help prints. `says` may have several lines, as `row`'s own verbs need.
- `bare`: what `be TARGET` alone runs. At most one for a type.
- `by_id`: what `be BE-7K3Q2M ARGS` runs, as `be DATABASE row BE-7K3Q2M ARGS`. At most one for a type.
- `makes`: what `be new` runs on a block it has just made (below), and nothing else does: `be` refuses it on a block that
  is there, and help shows it under `be new`. At most one for a type.
- `edits`: it changes the block. `be` refuses it before it runs where the account may only read, and a command may ask
  it of another (`edits`, below).

be-sdk-manifest refuses a command that names no type of the app, one named twice for a type, and one with the name of a
verb of `be`'s own that follows a TARGET: `ls`, `info`, `move`, `delete`, `download`, `sync`, `host`, `terminal-host` and
`help`. That list is in be-sdk-manifest, and `be` takes those verbs from it. The words that come first (`new`, `upload`,
`whoami`) are free, as the database's own `new` needs. A verb `be` gets later may take a name some app already uses:
that app's manifest is then refused with the reason, as any bad manifest is.

Only manifests are read for help, and no module starts:

- `be help` prints `be`'s own commands, then each app's by type. Where the apps cannot be read it prints its own and why.
- `be TARGET help` and `be help TARGET` print what that block takes.
- `be TARGET` of a type with no `bare` command lists its children, as now, and under them the verbs it takes.

## The protocol

Two more `#[interface]` modules of `be3:block-type` in be-sdk-type-api, beside `host` and `replicas`. All calls are
made under the command's own op, so they end with it. Nothing here names a GUI framework.

```rust
#[be_wasm_ops::interface(package = "be3:block-type", export)]
pub mod commands {
    pub struct Invocation {
        pub block: About,
        pub command: String,
        /// As typed after the command, but for `--json`.
        pub arguments: Vec<String>,
        pub json: bool,
        pub account: Uuid,
        /// Milliseconds since 1970, as the module has no clock.
        pub at: i64,
    }
    pub trait Commands {
        /// What it prints, or why it failed.
        async fn run(invocation: Invocation) -> Result<String, String>;
    }
}

#[be_wasm_ops::interface(package = "be3:block-type")]
pub mod command_host {
    pub trait CommandHost {
        async fn about(blocks: Vec<Uuid>) -> Vec<Result<About, String>>;
        async fn find(name: String, types: Vec<Uuid>) -> Result<About, String>;
        async fn referrers(block: Uuid) -> Result<Vec<About>, String>;
        async fn read(blocks: Vec<Uuid>) -> Vec<Result<Read, String>>;
        async fn write(block: Uuid, expected: Option<CommitId>, content: Written) -> Result<bool, String>;
        async fn create(inside: Uuid, blocks: Vec<NewBlock>) -> Result<Vec<Uuid>, String>;
        async fn rename(block: Uuid, name: String) -> Result<(), String>;
        async fn trash(block: Uuid) -> Result<(), String>;
        async fn run(block: Uuid, arguments: Vec<String>, json: bool) -> Result<String, String>;
        async fn edits(content_type: Uuid, command: String) -> Option<bool>;
        async fn input(argument: u32) -> Result<Vec<u8>, String>;
        async fn edit_text(label: String, text: String) -> Result<String, String>;
    }
}
```

- **Arguments** cross as typed. be-sdk-type-guest gets an `Arguments` that takes options and flags out by name and refuses
  what is left over, so every app's errors read alike. `--json` is `be`'s, anywhere before `--`, and the command then
  answers JSON. `be`'s `Options`, one struct of every verb's flags, goes.
- **Input.** `input(n)` is what argument `n` names: standard input for `-`, a file otherwise. It is asked only when a
  command wants it, so `import FILE`, `import -` and `write -` are one thing.
- **Output** is the text `run` answers, printed on standard output. An `Err` goes to standard error after `be: ` and `be`
  exits 1. No other exit code crosses: nothing tells failures apart today. An invocation a module does not answer (it
  crashed, or ran a step past `STEP_TIMEOUT`) fails saying which app's module stopped.
- **`About`** is a block's id, short id, type, name and whether the account may edit it.
- **`read`** answers the head and the content's bytes with the live session's journal folded in
  (`Modules::readable`), or nothing for a block never saved. Blocks asked for together are one request to the server.
- **`write`** is a compare-and-swap on the head read and answers false when another write came first, after the wait
  `Peer::update` makes. It takes only a type of the command's own module; any other block is changed by running its
  command. be-sdk-type-guest has the loop over both (`update(block, |content| edits)`), which gives up after as many
  refusals as `Peer::update` does. It describes the content and hands over its parts, so a save sends only those that
  changed, where `be` sends the whole now.
- **`create`** makes blocks under one, in one batch, which a CSV import needs. A `NewBlock` is a type, a name and the
  bytes of a plain file, which the host has the type make content of (`Change::FromFile`), or none for a blank one. So
  the database makes a page of text without knowing the text block's format.
- **`trash`** puts a block in Recently Deleted and leaves its parent's content to the command.
- **`find`** is `Tracker::find` for blocks of some types (`--links DATABASE`).
- **`run`** runs what `be BLOCK ARGUMENTS` would and answers what it would print: another app's command, or `be`'s own
  verb. The caller says whether it wants JSON. `-` among the arguments is still the standard input.
- **`edits`** answers whether a command changes its block, from the manifest, and nothing for a name the type has no
  command of, `be`'s own verbs among them.
- **`edit_text`** opens the person's editor as `be` does now, with the lines that say what it is, and answers what was
  saved. Merging it with what changed meanwhile is the command's.

No call registers a prefix. A block's prefix is derived metadata (`ROW_PREFIX`) which its type writes with its content,
so `be` registers it (`Peer::register_prefix`) whenever a write, a creation or an upload changes it, for any type.

`be` serves the calls in a new `commands.rs`, in the loop that waits for the command, as `Modules::ask_reading` serves
`read-part`. A nested `run` is the same loop inside it. Only the modules a command reaches start, which `Modules` does
already for sources that declare their types. `be sync` goes on starting all, as it asks each for its plain form.

**Following a block** is not built, as no command of the two apps would use it. When one does (a chat's `follow`, say):
`follow(block) -> Watch<Option<CommitId>>` yields the head or journal's end as they move, the command reads again, and
output becomes a call (`print`) in place of an answer. `be` then connects live (`connect_live`), which a cloud
environment's proxy refuses, so the command says that it needs it in its manifest, as `be` picks the connection first.

## A row's page

`row ID page ARGS` runs `ARGS` on the page through `run`, with the `--json` it was given, so `cat`, `write`, `append`,
`edit`, `info`, `download` and whatever the text app gets later work with no list of them in the database. A row with no
page gets one first when `edits` answers that the command changes its block. When it answers that it does not, or `page`
stands alone, nothing is printed, as `cat` does now. `be`'s own verbs, `delete` and `move` too, fail saying how to make one. `new --body TEXT` makes the page with its text in one
call of `create`.

`row ID` prints the page's text, which it gets by running the page's bare command without JSON. With `--json` that text is
the string in `body`, as now. The text block's `cat` prints the text whether or not JSON is asked for, as now.

## What stays in `be`

Signing in, `whoami`, `ls`, `info`, finding a target, `new`, `move`, `delete`, `download`, `upload`, `sync`, `host` and
`help`: they are the same for every type, or need the account, the disk or a connection that lives on. And
terminal-host (projects/be3/plans/deferred/terminal_host_in_its_app.md).

For them to know no type:

- **Finding a row.** The registry of prefixes (`be_block::PrefixRegistry`) is the block stack's, and maps a prefix to
  blocks. `looks_like_row` moves beside it. `be` finds the block, and its type's `by_id` command gets the id. This adds no
  other way to resolve one (projects/be3/decisions/database_prefixes_resolve_only_through_the_prefix_registry.md).
- **Moving and deleting** tell the parent's type with `Change::Child`, whatever it is; today `be` does it for folders
  alone and refuses a row's page. The database already answers: the row lets go of its page, as in be-host. Where the
  parent's content names the block nowhere, `be` takes the block out itself. A type that cannot list a block is still
  refused as a place to move one into.
- **`ls`** lists a database's pages like any children, where it now counts them apart and leaves them out of `--json`.
  That is long for a database of thousands, which is accepted: `be Issues` prints its rows, and only `be Issues ls` its
  children. To stay one request a level, `ls` counts what is inside only the blocks whose type takes children people add
  (`adds_children`), so what is inside a page or a database is no longer
  counted. It prints the prefix of any block that has one.
- **`be new TYPE NAME [--in TARGET] [ARGUMENTS]`** takes the place of `new-database`. TYPE is the name `ls` prints, or the
  type's id where two apps use one name. It makes
  the block with its type's blank content, and where the type has a command that `makes` runs it with the rest of the
  arguments before the parent lists the block. If that fails the block goes to Recently Deleted and `be` fails. A
  database's gives it a list view, a Title field and its prefix: `be new database Issues --prefix BE`.

## Builds

Nothing of a command is compiled into `be`, so it runs commands it was not built with like any other, from what the
manifest says. A deployed `be` reads the manifests and modules of its own release by hash, and the server refuses a `be` of
another build, so the two differ only where somebody stages other apps beside a `be`. Then, as in be-host:

- a manifest with something this build does not know is skipped and reported (`be_tool_cli::apps::found`), and its
  blocks still take `be`'s own verbs;
- a module whose protocol differs does not start or answer, and the command fails naming the app.

Neither protocol has a version or is frozen. Apps shipped apart from be3 will need the type protocol frozen first, and
this one goes with it.

## Lines

Estimates from reading. be-tool-cli's `src`, without tests, goes from 6,030 to about 4,180 lines.

| | lines |
|---|---|
| Out of be-tool-cli: of `tracker.rs` | 1,600 of 2,032 |
| of `cli.rs` (verbs, row printing, pull requests, usage, flags) | 500 of 959 |
| `csv.rs`, and of `prefixes.rs` | 70 |
| Into be-tool-cli: `commands.rs` (serving the calls, help, `new`) | 320 |
| Into be-type-database: the commands, less what the calls and `Arguments` do | 1,850 |
| be-type-text: its commands | 80 |
| be-sdk-type-api, be-sdk-type-guest | 330 |
| be-sdk-manifest, and the two manifests | 200 |

So about 2,170 go and 2,780 come: the repository grows by some 600 lines, for a protocol any app can use.

## Steps

Each updates projects/be3/guides/tracker.md, type_modules.md ("The protocol") and adding_a_block.md where it makes them
wrong, and `USAGE`. Each verb leaves `be` in the step its app gets it. The tests of be-tool-cli that call a `Tracker`
method that leaves run the command line instead (`cli::run` against a real server, with `be_type_bundle::sources()`),
and keep what they check.

### 1. The protocol, and the text block's commands

`commands` in the manifest, both interfaces with the calls text needs (`read`, `write`, `input`, `edit_text`), `Arguments`
and `update` in be-sdk-type-guest, `commands.rs` in `be`, help from the manifests, and text's `cat` (bare), `write`,
`append` and `edit`. `be ROW page VERB` runs them. The database's own reading and writing of a page stays as it is
until step 4. Every later call lands with the first command that uses it.

Tests: a command of a type `be` does not link runs, is listed by help with no module started, and fails with its
message and exit 1 (an app of be-tool-cli's tests, staged beside it); `-` reads standard input for it; a write that
lost the race is made again on what won; an account that may only read is refused before the module starts; a module
that stops is named; a manifest that takes one of the verbs that follow a target is refused.

### 2. `be`'s own verbs know no type

Moving, deleting, `ls` and prefixes as above, and `looks_like_row` in be-block. `row_pages` and `refuse_row_page` go.

Tests: a page deleted or moved with `be` leaves its row without one; an uploaded database is found by its prefix, without
`be` decoding it.

### 3. The database's fields

Depends on: step 1.

`fields`, `option` and `add-column`, with `about`, `find` and `referrers`. Reading a database with its inverse columns
(`load`, 40 lines) is in both places until step 4.

Tests: a relation made by a database's name links to it, and named through a view of it too; `fields` of a database says
which others link to it. What `a_choice_option_takes_a_colour_an_icon_and_closes_rows` checks holds.

### 4. The database's rows

Depends on: steps 2 and 3.

`rows`, `new`, `row` with all its verbs, and `import`, with `create`, `rename`, `trash`, `run`, `edits`, and `be ID` through
`by_id`. What `be` uses of be-sdk-ui-database (`shown_text`, `parse_cell_value`, the labels of rows) moves to
be-type-database, so that its module does not link be-sdk-ui; what needs a `BlockLabel` stays. `pull-request` stays in `be`
for this step and runs `row ID --json` and `row ID set`.

An import looks titles and old ids up in maps. Today it goes through every row for each cell, and a module's step is
stopped after ten seconds.

Tests: a CSV of 5,000 rows that link to each other imports; a row's page takes a command only the text app
knows; `row ID --json` has the page's text as a plain string in `body`; `page delete` of a row with no page makes none.

### 5. Pull requests, `be new`, and the dependencies go

Depends on: step 4.

- `pull-request EVENT-FILE [--field Status] [--review "In review"] [--done STATUS]` in the database app, which reads the
  event with serde_json. The options take the place of `BE3_STATUS_FIELD`, `BE3_REVIEW_STATUS` and `BE3_DONE_STATUS`, as a
  module has no environment, and `.github/workflows/tracker.yml` passes those the repository has set.
  GitHub takes that file from the pull request's merge with main, while `be` is always the live one. So the new file
  fails against the old `be` from the moment this step's pull request opens until its deploy: rerun what failed then. A
  pull request whose merge is still from before the step runs the old file after the deploy, whose variables `be` no
  longer reads, so its rows get the defaults. Before landing, whoever can read the repository's variables says in the pull
  request whether they differ from the defaults; if so, rows moved by such a pull request are set by hand.
- `be new` in place of `new-database`, with the database's `create`. Tests: a database made so has its
  prefix and a Title field; a `create` that fails leaves the block in Recently Deleted and no parent listing it; `create`
  is refused on a database that is there.
- be-tool-cli no longer depends on be-type-database, be-type-text or be-sdk-ui-database, but for its tests. A test
  holds it to no be-type-* crate but be-type-terminal, reading its Cargo.toml.

The plan then goes, with what its guides do not say of why a command lives in the type module as a decision.

## Rejected

- **A module of its own for commands.** One more file for each app to build, stage, hash and download, with the same types
  linked again. It is what to do if step 1 or 4 finds that the commands make be-host's module much larger.
- **The app's own wasm, run headless** as `be BLOCK host` runs a host component. It needs the root, the stack's instance
  and a live connection, which a cloud environment's proxy refuses, and links beui.
- **An edit of another type's block as bytes.** The writer would link that type, which ties two apps' builds together.
- **Usage the host parses** (typed arguments in the manifest). `FIELD+=VALUE` and CSV need the app's own parsing anyway,
  so there would be two.
- **Structured output that `be` prints as text or JSON.** Each app's text is its own, and the database needs serde_json for
  GitHub's events.
