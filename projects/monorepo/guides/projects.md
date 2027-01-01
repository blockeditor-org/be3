# Projects

The repository holds independent projects, each in its own directory under `projects/`, built by one
buck2 build and checked by one `./scripts/verify`:

- `projects/be3`: be3 (projects/be3/AGENTS.md).
- `projects/cvl`: a small language and its bootstrap compiler, in TypeScript
  (projects/cvl/AGENTS.md).
- `projects/citygame`: a first-person city game that runs as a web page, in plain JavaScript
  (projects/citygame/AGENTS.md).
- `projects/monorepo`: the build every project uses.

## Layout

At the root are only what buck2, cargo and git look for there, and what every project shares:
`.buckconfig`, `BUCK.v2` and `PACKAGE` (the root package: the crates' plan, `//:clippy.toml` and
the commands a person runs), `platforms.bzl` (which composes every project's build plans, below),
the Cargo workspace (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `.cargo/`),
`scripts/`, `third-party/` and `.github/`.

A project's directory holds:

- `PACKAGE`, which calls `project()` (projects/monorepo/buck/project.bzl) once with the project's
  settings for the build's rules: which projects it may depend on, its Rust fixer and crate
  families, the files its crates read beside their manifests, and its snapshot compare. Every
  package below reads them with `project_settings()`.
- `crates/NAME/`: its Rust crates, if it has any, one directory each, flat; the root Cargo.toml's `members`
  glob says so, and the bootstrap, buckify and the Rust fixer find crates from those members.
- `AGENTS.md`, and a `CLAUDE.md` that includes it: what an agent reads before working in the
  project, with its guides, its commands and its own design principles.
- `guides/`, `plans/` and `decisions/`, as the root AGENTS.md describes them.
- `ubuntu_packages.txt`: the Ubuntu packages `./scripts/setup` installs for it, a package a line.
- `buck/`: its own rules and platforms, which the rules in projects/monorepo/buck know nothing
  of (be3's apps, wasm, programs and Android, and its build plans in `buck/platforms/plans.bzl`).
- `scripts/`: commands of its own (be3's `be`), when it has any.
- anything else the project needs, in a directory of its own.

projects/monorepo holds the buck2 rules and platforms (`buck/`, with the toolchains cell at
`buck/toolchains`), the build's own crates (the bootstrap, verify, buckify's tools, the build
server's storage and the libraries they share), the servers' NixOS configurations (`servers/`),
and the guides to all of these. Nothing in it names a project: it finds what to build, fix, test,
compare and report by rule kind and provider, and a project hooks in through its `project()`
settings, its targets of those kinds and its plans. Tools that know one project's code, such as
be3's Rust fixer, paint comparer and `be-tool-local`, stay in that project.

Every path in the repository's files, in prose and code alike, is written from the root:
`projects/be3/guides/beui.md`, `//projects/cvl:mistakes`.

## Dependencies between projects

A crate may depend only on crates of its own project and of the projects its `project()` names in
`depends_on`, which is checked when its BUCK file loads (projects/monorepo/buck/rust/layers.bzl),
before the project's own crate families (`rust_layers`; be3's in projects/be3/buck/layers.bzl,
projects/be3/guides/repository.md). be3 may use projects/monorepo's libraries; cvl and
projects/monorepo depend on no other project, and nothing depends on be3 or cvl. A
dev-dependency is not checked. Labels are not crate dependencies: a project's settings and
targets name its own tools, which projects/monorepo's rules run.

Every Rust crate is a member of the one Cargo workspace at the root, and every third-party crate
has the one version `[workspace.dependencies]` pins (projects/monorepo/guides/dependencies.md).

## A new project

1. Make `projects/NAME/` with `AGENTS.md`, a `CLAUDE.md` of `@AGENTS.md`, a `PACKAGE` that calls
   `project()`, a `BUCK.v2` (not `BUCK`, which macOS cannot hold beside `buck/`) that calls
   `package_fix()`, and its crates under `projects/NAME/crates/`, each with a `Cargo.toml` and a
   `BUCK` that calls `cargo_crate()` or `cargo_package()` (projects/monorepo/guides/buck2.md).
2. Add `projects/NAME/crates/*` to the root Cargo.toml's `members`.
3. List it under Projects in the root AGENTS.md and in this guide.
4. Run `./scripts/buckify`, then `./scripts/verify`.

## A new language

Nothing in `./scripts/verify` names a language but the check pass. projects/monorepo/buck/dev/verify.bxl
finds what to build by rule kind and provider over `root//...`, so a language's rules need only
give it the same kinds of target:

- **Fixes**: a `fixer` (projects/monorepo/buck/dev/verify.bzl) for each of its formatters and
  autofixes, a command the fix action runs over a package's files, or its directory, by suffix,
  and `source_fix`es that run them: each package's `:fix` (`package_fix`), whose output is the
  package's files as the fixers leave them. projects/monorepo/crates/be-tool-verify writes them
  into the checkout. A project may add fixers of its own, as be3's `rust_fixer` does.
- **Tests**: `be_test` (projects/monorepo/buck/dev/test.bzl) around anything with a `RunInfo`:
  its `[run]` action runs the test on the build server, and its output is what
  `./scripts/test` and verify read. Give it `names`, a file of its tests' full names, for
  `./scripts/test NAME` to find it, and `snapshot_attrs()` when it makes snapshots
  (projects/monorepo/guides/buck2.md, Snapshots).
- **Checks**: what a language compiles that no test builds is built by verify's check pass,
  `rust_checks` (projects/monorepo/buck/rust/checks.bxl) for Rust, which a target labelled
  `not_checked` stays out of; a language adds its own beside it in verify.bxl.

Its toolchain is hermetic, as Rust's is: a pinned download declared in
third-party/dependencies.json and served from our CDN (projects/monorepo/guides/dependencies.md),
and a toolchain target in projects/monorepo/buck/toolchains/BUCK, never what is installed on a
machine, since every action runs on the build server. Its macros live in
`projects/monorepo/buck/LANGUAGE/`, as Rust's live in `projects/monorepo/buck/rust/`, and its
third-party lockfile and generated rules in `third-party/LANGUAGE/`, one for the whole
repository.

TypeScript and JavaScript, which Node runs as they are, need only `node_binary` and `node_test`
(projects/monorepo/buck/node/defs.bzl), as projects/cvl/BUCK uses them: no project runs Node by rules
of its own. A genrule runs a `node_binary` for what a build makes with it, and a test that drives
Chromium has `BROWSER_ENV`, as in projects/citygame.
