# Projects

The repository holds independent projects, each in its own directory under `projects/`, built by one
buck2 build and checked by one `./scripts/verify`:

- `projects/be3`: be3 (projects/be3/AGENTS.md).
- `projects/cvl2`: a compiler for its own language that writes Minecraft datapacks
  (projects/cvl2/AGENTS.md).
- `projects/monorepo`: the build every project uses.

## Layout

At the root are only what buck2, cargo and git look for there, and what every project shares:
`.buckconfig`, `BUCK.v2` and `PACKAGE` (the root package: the crates' plan, `//:interfaces.lock`,
`//:clippy.toml` and the commands a person runs), the Cargo workspace (`Cargo.toml`, `Cargo.lock`,
`rust-toolchain.toml`, `clippy.toml`, `.cargo/`), `scripts/`, `third-party/` and `.github/`.

A project's directory holds:

- `crates/NAME/`: its Rust crates, one directory each, flat. `./scripts/verify`, the bootstrap
  and the Rust fixer find a project's crates here and nowhere else: code outside it, such as
  projects/be3/compile_fail, is built only by the targets that name it.
- `AGENTS.md`, and a `CLAUDE.md` that includes it: what an agent reads before working in the
  project, with its guides, its commands and its own design principles.
- `guides/`, `plans/` and `decisions/`, as the root AGENTS.md describes them.
- anything else the project needs, in a directory of its own.

projects/monorepo holds the buck2 rules and platforms (`buck/`, with the toolchains cell at
`buck/toolchains`), the build's own crates (the bootstrap, verify, buckify's tools, the build
server's storage and the libraries they share), the servers' NixOS configurations (`servers/`),
and the guides to all of these. Tools that know one project's code, such as be3's Rust fixer,
paint comparer and `be-tool-local`, stay in that project, and the rules in `buck/` name them by
label.

Every path in the repository's files, in prose and code alike, is written from the root:
`projects/be3/guides/beui.md`, `//projects/cvl2/crates/cvl2:test`.

## Dependencies between projects

A crate may depend only on crates of its own project and of the projects `PROJECTS` in
projects/monorepo/buck/rust/layers.bzl names for it, which is checked when its BUCK file loads,
before the crate families' own rules (projects/be3/guides/repository.md). be3 may use
projects/monorepo's libraries; cvl2 and projects/monorepo depend on no other project, and
nothing depends on be3 or cvl2. A dev-dependency is not checked. Labels are not crate
dependencies: projects/monorepo's rules run be3's tools through them.

Every Rust crate is a member of the one Cargo workspace at the root, and every third-party crate
has the one version `[workspace.dependencies]` pins (projects/monorepo/guides/dependencies.md).

## A new project

1. Make `projects/NAME/` with `AGENTS.md`, a `CLAUDE.md` of `@AGENTS.md`, and its crates under
   `projects/NAME/crates/`, each with a `Cargo.toml` and a `BUCK` that calls `cargo_crate()` or
   `cargo_package()` (projects/monorepo/guides/buck2.md).
2. Name it in `PROJECTS` in projects/monorepo/buck/rust/layers.bzl with the projects it may use,
   and give its crates' names a family in `FAMILIES` there.
3. List it under Projects in the root AGENTS.md and in this guide.
4. Run `./scripts/buckify`, then `./scripts/verify`.

## A new language

Nothing in `./scripts/verify` is about Rust but the check pass. projects/monorepo/buck/dev/verify.bxl
finds what to build by rule kind over `root//...`, so a language's rules need only give it the
same kinds of target:

- **Fixes**: a `source_fix` named `:fix` in each package (`package_fix`, in
  projects/monorepo/buck/dev/verify.bzl), whose output is the package's files as its formatter
  and autofixes leave them. projects/monorepo/crates/be-tool-verify writes them into the
  checkout. A language's formatter is added to `source_fix`'s action beside rustfmt's and
  Starlark's.
- **Tests**: `be_test` (projects/monorepo/buck/dev/test.bzl) around anything with a `RunInfo`:
  its `[run]` action runs the test on the build server, and its output is what
  `./scripts/test` and verify read.
- **Checks**: what a language compiles that no test builds is built by verify's check pass,
  which today queries only `rust_library` and `rust_binary`; a language adds its own kind there.

Its toolchain is hermetic, as Rust's is: a pinned download declared in
third-party/dependencies.json and served from our CDN (projects/monorepo/guides/dependencies.md),
and a toolchain target in projects/monorepo/buck/toolchains/BUCK, never what is installed on a
machine, since every action runs on the build server. Its macros live in
`projects/monorepo/buck/LANGUAGE/`, as Rust's live in `projects/monorepo/buck/rust/`, and its
third-party lockfile and generated rules in `third-party/LANGUAGE/`, one for the whole
repository.
