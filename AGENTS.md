Monorepo of independent projects, all built with buck2 and checked by one `./scripts/verify`.

You are inside of an Ubuntu VM. You may install and remove programs as needed, and free up disk space if it runs out.

Projects (projects/monorepo/guides/projects.md):
- projects/be3: be3, the block editor and everything it is made of (be-host, the block stack, the apps, beui, tabletop). Read projects/be3/AGENTS.md before working in it.
- projects/cvl: cvl, a small language with dependent types whose compilers are libraries written in it, and its bootstrap compiler. Read projects/cvl/AGENTS.md before working in it.
- projects/citygame: a first-person city game that runs as a web page, in plain JavaScript. Read projects/citygame/AGENTS.md before working in it.
- projects/monorepo: the build and its tooling, which every project uses: the buck2 rules (projects/monorepo/buck/), the bootstrap and verify, the build server and the servers' NixOS configurations.

A path in any file of the repository is written from the repository's root, whichever project the file is in.

Guides:
- projects/monorepo/guides/projects.md: the projects and how the repository is laid out, where a new project's files go, which project may depend on which, and what a new language's build rules must give `./scripts/verify`
- projects/monorepo/guides/bootstrap.md: projects/monorepo/crates/be-tool-bootstrap, the prebuilt tool every script runs, and how CI publishes and pins it
- projects/monorepo/guides/buck2.md
- projects/monorepo/guides/build_server.md
- projects/monorepo/guides/servers.md: the servers' NixOS configurations in projects/monorepo/servers/, deploying a change, installing a new machine
- projects/monorepo/guides/dependencies.md: every third-party dependency: where each kind is declared and pinned, the crates' `[workspace.dependencies]`, third-party/dependencies.json, our CDN and `./scripts/deps`
- projects/monorepo/guides/parallel_agents.md: many agents at once, with `./scripts/factory`: the queue of tasks, builder sessions, reviewers, batches and landing on main, flaky tests
- projects/monorepo/guides/running/local_buck2.md: building with buck2 on this machine when no build server is reachable
- projects/*/plans/: one file per plan of work not built yet, in the project it is for: its goal, the design what is left needs, and the open steps. Remove work from a plan as it lands. A step that needs another plan's step (or another step of its own plan) first says so on a `Depends on:` line of its own; a line at the top is only for what the whole plan needs. The plans form a DAG; keep it acyclic and current when a plan lands, splits or changes. No step asks for testing on anything but the Linux VMs agents run in: code for other platforms (Windows, macOS, Android, headsets) is compile-checked, reviewed and tested on Linux where its behaviour can be, never on the platform itself. A project's plans/deferred/ holds plans and parts of plans set aside until the user picks them up: don't start them unasked.
- projects/*/decisions/: one file per decision, in the project it is about: what was decided, why, and what was rejected. Check it before re-proposing something it records as rejected.

Commands (builds run on the build server, and a builder's `./scripts/buck` and `./scripts/test` on its own machine; see projects/monorepo/guides/buck2.md and projects/monorepo/guides/build_server.md):
- `./scripts/verify`: the check, and the compile check: always run it before you finish. It compiles every first-party target on Linux and the apps' wasm, applies autofixes, accepts new and changed snapshots, and runs every lint and test. Use it instead of cargo, which no longer builds the workspace. Use a 10-minute timeout. CI runs the same thing on pull requests and pushes what it changes.
  - Write code however is natural and let its autofixes tidy it; don't do these by hand. It formats code (including `view!` bodies), splits tests into one per file, and renames `foo/mod.rs` to `foo.rs`.
- `./scripts/test NAME`: runs the tests whose full names (module path and function, such as `media::tests::plays::plays`) contain NAME, so NAME may also be a module path like `media::tests`, and prints all their output, passing or failing. It finds their tests and runs each, natively or as wasm, and brings back only their output. `--update` accepts the snapshots they make.

Each project's AGENTS.md lists the commands that run it.

Do:
- Use commit messages of the form `type: message`, ending with a Co-Authored-By line naming your model.
- When done, open a pull request on GitHub. Don't watch it, subscribe to it or check on it, and don't create routines or check-in timers.
- If a build fails because of the build server (it is down, refuses the key, or drops calls; projects/monorepo/guides/build_server.md), rerun the command once. If it fails again, stop working and ask the user how to continue.
- To stop a process, kill its PID, or use `pkill -x NAME` to match the process name. Never `pkill -f PATTERN` or `kill $(pgrep -f PATTERN)`: each command runs as `bash -c '<the command text>'`, so the pattern also matches the shell the command runs in, and pkill kills that shell and the rest of the command with it.
- When updating GitHub Actions workflows, remember that the new version also runs on open pull requests whose checkout lacks main's changes. Make sure it can't misbehave on such a checkout, such as leaking a secret or pushing somewhere it shouldn't. Their CI failing is fine: don't keep steps or fallbacks so that old checkouts pass.

Design principles:
- Do not edit this list.
- If a request seems to require violating one of these, confirm with the user using AskUserQuestion before going ahead.
- If a request asks for a feature that seems to violate standard conventions or user expectations, use AskUserQuestion to confirm.
- These apply to every project; each project's AGENTS.md adds its own.
- General:
  - One obvious way to do things: prefer one canonical API for a concept. Don’t add parallel forms that users must choose between and we must maintain.
  - Ignore backward compatibility for data that is not frozen: change any saved or serialized format however a change needs, with no migrations, renames kept for old names or fallbacks for old data. The frozen ones (Frozen formats, below) change only by adding to them, and a failing frozen test means the change is wrong, not the test, unless it says that older builds still read it and asks for a new record.
  - Treat everything in the repo as in scope for any task. Fix bugs and missing features at their source (in beui, for example) rather than working around them, and update any guide you find out of date.
  - Do not edit files named README.md.
  - Write guides for agents. Add something to a guide only if a summary of that area written from scratch would include it. Put notes that only help humans in the PR description, the handoff message, or both.
  - Don't repeat in other files what AGENTS.md already says; every agent reads it at startup.
- Build system (buck2):
  - Keep `./scripts/verify` and `./scripts/ci` to exactly one buck2 invocation each, so buck2 can run everything in parallel.
  - Write anything that runs locally after that invocation in Rust, not shell. Rust has fewer footguns, and it compiles remotely inside the same invocation at almost no cost.
- Servers:
  - The Nix configurations in projects/monorepo/servers are the source of truth for the servers. Whatever changes on a server changes there, and an update is one Nix switch: nothing is installed, copied or configured by hand.
  - Nix never builds our own code. buck2 builds it, and the configurations take what it built.

Frozen formats (projects/be3/guides/frozen_formats.md). Every later build must read what an earlier one saved, so check here before you edit a type that is saved:
- Never changes:
  - the encoding (be-wasm-schema) and how a document splits into parts (be-lib-parts)
  - how keys are derived and bytes sealed, signed and hashed (be-block-keys), parts packed and sealed (be-block-store) and a backup sealed (be-server)
  - the ids in `schema.lock`, and those of metadata keys and block types
  - an enum marked `closed`, what a signature covers (`SignedBytes`, `Reduced`), the row keys and table numbers of be-block-client's refs.rs, the words in be-server's columns, and how objects lie on disk (`objects/ab/…`, be-block-store)
  - the links people keep: `#invite/CODE`, `#contact/CODE`, `#share/CODE` (be-host-stack)
- Only gains fields and cases, every other type marked `#[schema(frozen)]`:
  - documents: be-type-text; `Folder`, `Workspace` and `FileHeader` in be-type-workspace; `ImageHeader` in be-type-image
  - be-block-commit, be-block-content's metadata (with `TagColor` in be-block), access logs (be-block-keys, be-block-graph), the account's block (be-block)
  - signed logs and what is said in them (`Said`, `Payload` and `Authored` in be-block-client)
  - what a device keeps (be-block-client, and `Noted` in be-block-store), and `.block` files (be-block-client)
  - `EscrowKey` and `Letter` in be-block-protocol, of which else only `KeyKind` is frozen
- Only gains fields: an agent's credentials (JSON, be-host-stack)
- Changes by a migration: the tables of `metadata.sqlite` (be-server), `be-refs.sqlite3` (be-block-client) and `accounts.sqlite3` (be-host-stack)
- Not frozen: every other block type (databases, canvases and PDFs among them), settings, sessions, edits not yet in a commit, thumbnails, search indexes, and the protocols between builds

Nothing catches a changed meaning with the same bytes (seconds that become milliseconds): add a field instead.

In your handoff message, mention any of these that apply:
- Small issues you encountered, or small things you noticed that could make the code or application better.
- New principles or constraints in a user message that may deserve to be added to the design principles list.
- Existing code you noticed that violates a design principle.
- Anything that took several tries to figure out and could be clarified for future agents.
