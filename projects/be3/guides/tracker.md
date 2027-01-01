# The tracker

The project's issues live in be-host as databases: an Issues database with Relation columns to
Projects and Milestones, in a workspace shared with the agents that work on them. Agents read
and change them with `be` (`projects/be3/crates/be-tool-cli`), and GitHub moves rows as pull requests open
and merge. be-host's search finds an issue by its short id and the text of its text cells: each
row is a search document (`Database::search_text_in`).

## Running it

`./projects/be3/scripts/be ARGS`; `./projects/be3/scripts/be help` lists everything. The server refuses a `be` from
another build, so on every run the script reads the live build's id from
`https://be3.pfg.pw/live/be-release`, which each deploy rewrites (projects/be3/guides/hosting.md), and runs that
build's `be` with its `build-info.json`, downloaded once into `target/tools/be-BUILD/`
unpinned: the CDN is trusted for it (projects/be3/decisions/be_is_downloaded_unpinned.md). Reading the id
is one network round trip on every run, so `./projects/be3/scripts/be` needs the mirror even when that `be`
is already downloaded. A `be` built from the checkout
(`./scripts/buck run //projects/be3/crates/be-tool-cli:dev -- ARGS`, with every app's manifest and type
module beside it for the block types it reads) talks only to a dev server built
from the same tree.

`be` uses HTTP posts (`/api/be/http`), since a cloud environment's proxy refuses websockets;
requests made together share one post. It caches the encrypted objects it reads in
`~/.cache/be3/be/ORGANIZATION` (`BE3_CACHE`). be-block-client tunnels through `HTTPS_PROXY` and
trusts `SSL_CERT_FILE`, which is what a cloud environment's proxy needs.

### Credentials

`be` reads `BE3_AGENT_CREDENTIALS`, the JSON copied from the host's Agents dialog
(`server`, `organization`, `token`, `recovery_phrase`; all secret). `./projects/be3/scripts/be` reads it
as every tool reads a key (`be_lib_prompt::Saved`): from `BE3_AGENT_CREDENTIALS`, then
`.agent-credentials` at the checkout's root, then `~/.config/be3/agent-credentials`, asking for
it at a terminal and saving it there when none has it, and passes it on. The bundle
overrides the separate `BE3_SERVER`, `BE3_ORGANIZATION`, `BE3_TOKEN` and `BE3_RECOVERY_PHRASE`.
`BE3_AUTHORIZATION` sets the gateway header; without it `./projects/be3/scripts/be` sends the one in
`.gateway-authorization` at the checkout's root or `~/.config/be3/gateway-authorization`, and a
cloud proxy may add it itself. A bundle
with `"authentication": "proxy"` has no token: the proxy injects it into the request's
Authorization header, and `be` greets the server with no token (`Credentials::Header`), which
signs it in with that header (projects/be3/guides/hosting.md, Proxy account credentials).

## Commands

A command names a target, then a verb that depends on what the target is:

```text
be ls                                   workspaces and what is shared with this account, with short ids
                                        and which it may write in (`writable` with --json)
be Issues rows Status!=Done Project=Launch
be BE-7K3Q2M                            a row by id: its fields and page
be Issues new "Fix the login" Status="To do" "Blocked by=BE-4HV8ND" --body "Steps..."
be Issues row BE-7K3Q2M set Status=Done "Blocked by-=BE-4HV8ND"
be BE-7K3Q2M page append "Fixed in #412."
                                        a row's page is a text block: `page` alone prints
                                        it; it takes cat, write, append, edit, info and
                                        download, and write, append and edit make it
be BE-7K3Q2M page edit                  its page in $EDITOR, merged with changes since
be Issues option Status Shipped closed=yes --new
                                        add a choice (without --new, change one)
be Issues fields                        its fields and their options
be Issues add-column "Blocked by" relation --links Issues --multiple --inverse Blocking
be Issues import issues.csv             Linear's export, or any CSV
be Issues download issues.block         a block and everything in it, as one file
be upload issues.block --in a1f3        a copy, here or in another organization
be a1f3 append "One more thing."        a text block: cat (bare too), write, append
be a1f3 edit                            any block whose plain file is text, in $EDITOR
be Code sync ~/code [--watch]           projects/be3/guides/sync.md
be a1f3 terminal-host                   projects/be3/guides/terminal.md
```

What `be` has no verb for after a target is the command of the app of the target's type, such as
the text block's `cat` or a database's `fields`, `option` and `add-column`: a program of that app,
which `be` runs on the block with what was typed as it was typed, its standard input and its exit
code (projects/be3/guides/adding_an_app.md, Commands; projects/be3/guides/apps/runtime.md, Headless).
`be help` prints what every app's take, `be help TARGET` what one block does. `be`'s verbs are built in, as are a database's other ones and a row's.

`--json`, before the target or with a verb of `be`'s, prints JSON. A target is a full id, the last eight hex digits `be ls` prints, or a
name, resolved by `Tracker::find`. Field values match option names, row titles or row ids,
ignoring case. A relation of several rows takes `FIELD=A,B`, `FIELD+=A` and `FIELD-=A`, and so
does its inverse column. `new-database` and `upload` without `--in` go into the one workspace the
account may write in.

`move` and `delete` have the block's parent let go of it through the parent's type
(`Change::Child`), whatever that is: a row whose page is moved or deleted has none then. A
parent that names the block and keeps it, as a text keeps its links, is refused with nothing
changed. `ls` lists a row's page as any child, and counts what is inside only the blocks whose type
takes children people add.

### Row ids and prefixes

A row id is its database's prefix plus six characters derived from the row's own id, so it is
stable and needs no coordination. A row id alone resolves only through the prefix registries
(`be_block::PrefixRegistry`, a workspace settings kind, projects/be3/guides/settings.md); a prefix no
registry lists fails, and one shared by two databases asks you to name the database.
`new-database`, `upload` (by the prefix in a block's metadata, `ROW_PREFIX`) and the database
editor register databases; moves keep the registries right.

### Block files

`download` and `upload` read and write the block file format
(`projects/be3/crates/be-block-client/src/transfer.rs`), which be-host's Export as and Import also use
(frozen: projects/be3/guides/frozen_formats.md). `download` collects the tree as Export as does
(projects/be3/guides/blocks/host.md, "Exporting and importing"). `upload` gives every block a new id and
rewrites ids inside the file to match.

## Working on a row

When a task names a row, read it with `be ID` first, and put its id in the pull request's title,
body or branch name so GitHub moves it. File small problems you notice but don't fix as new
rows.

## How it fits together

- **Rows** are `be-block-model` objects in `Database`, so cells merge. A row's page is a text
  block under the database, made on first use. Multi-row relations keep each link as its own
  key (`DatabaseRow::links`) so concurrent additions both stay; an inverse column is computed
  (`inverses`), not stored. A row says when it was made and by which account
  (`DatabaseRow::made`), which whoever makes it sets and nothing changes after: a copy keeps it.
- **Order.** Rows keep a manual order, the order of `Database::rows`: dragging a card or a list
  row (or Ctrl+Shift with an arrow key) moves it there with `ViewData::move_row`, and into another
  group sets its group value, in one edit. A sort decides the order instead, so a sorted list
  does not drag and a sorted board only carries cards between columns, opening the gap where
  the sort will put the card (`ViewData::slot_in`). Schema fields reorder the same way.
- **Writes.** `be` links the database app's types crate (`database_types`) and applies the same
  `Edit`s the editor does, publishing through `Tracker::edit`. Every other block type goes
  through its type module as bytes (`ToFile`, `Apply` of `FromFile`, `Change::Child`). An app's
  command writes as its editor does, through a block stack of its own.
- **Agents.** Any member adds one from the host's Agents menu; only its creator (or an
  administrator, through the members list) lists or removes it, as a member (`Query::Members`,
  `Op::DeleteAgent`). The server makes a passwordless editor account and token (`CreateAgent`); the
  host makes its recovery phrase and writes its public key into the creator's contacts, so the
  creator's devices can share with it. An agent sees only what is shared with it: share a workspace
  with it for `be` to write in. Removing the agent deletes its account and what was sealed to it.
- **A block's agent.** For a program that hosts one block from a machine trusted less than the
  person's devices, such as a terminal host in a cloud VM, an app with `"block_agents": true`
  calls `create-block-agent` for its own block, one below it, or one it made that still
  sits alone in the person's Unfiled (projects/be3/guides/apps/host_services.md).
  The server (`Op::CreateAgent` with `bound_to`, which needs Manage on the block) grants the agent
  Edit there, and it reaches that block and the blocks under it and nothing else:
  `blocks::Visibility` answers no access outside them, so every key, object, listing and session
  answer is limited to them, and `client::bound_may` refuses the calls that reach past one block
  (agents, contacts but listing them, organizations, members, pairing, access, trashing, making a
  block outside it, moving the block itself). It never administers, and its role never changes.
  A block summary still names its parent, and its content its references, so their ids reach it.
  It is listed in the block's access list, not the Agents menu; a block has at most `MAX_AGENTS_PER_BLOCK` and a
  creator `MAX_BLOCK_AGENTS_PER_CREATOR`, apart from the creator's own agents. It reaches no
  further than its creator: once the creator no longer manages the block, or the agent loses
  its grant, or the block is collected, it is deleted (`forget_orphaned_block_agents`, after
  every grant, move, role, member or contact change and collection), and only a creator who
  manages the block rotates or removes it. While the block is in the trash its connections
  close and its calls are refused, and it stays for Restore. A new connection replaces its open
  one, which the server closes and whose sessions it leaves at once, and `Op::RotateAgentToken`
  revokes every older token.
- **GitHub.** `.github/workflows/tracker.yml` runs `be DATABASE pull-request` from the default
  branch (never PR-head code) with `BE3_TRACKER_DATABASE`, `BE3_TRACKER_CREDENTIALS` and
  `BE3_TRACKER_AUTHORIZATION`: rows named in the branch, title or body move to
  `BE3_REVIEW_STATUS` when the PR opens and to `BE3_DONE_STATUS` (or the status column's first
  closed option) when it merges.
