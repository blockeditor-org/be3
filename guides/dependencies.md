# Third-party dependencies

Every third-party dependency is declared in one of a few places, each with a lockfile beside it
that a tool writes:

| What | Declared (by hand) | Pinned (generated) |
|---|---|---|
| Crates | `[workspace.dependencies]` in the root `Cargo.toml` | `Cargo.lock`, `third-party/rust/downloads.bzl` (the bootstrap's lock step) |
| The sysroots' Ubuntu packages | the sets in `third-party/sysroot/BUCK` | `third-party/sysroot/packages.bzl` (`./scripts/verify`) |
| PDFium's repositories | its revision, `./scripts/buck run //:pdfium -- REVISION` | `third-party/pdfium/sources.bzl` |
| Everything else: toolchains, tools, SDKs, prebuilt libraries, sources | `third-party/dependencies.json` | `third-party/dependencies.lock.json` (`./scripts/deps`) |

The servers' NixOS inputs and images (servers/) and GitHub Actions versions keep their own pins,
and fonts are checked in. `third-party/dependencies.bzl` is the one way a BUCK file downloads a
file: `dependency_archive` and `dependency_file` (http_archive and http_file, `once = True` for
`configured_once`), `dependency_version` and `dependency_files`. buck2 takes one URL per
download, so there is no fallback between hosts.

## Crates

A crate names each third-party crate as `NAME.workspace = true`, or
`NAME = { workspace = true, features = [...] }`, adding the features it needs: the root's entry
holds only the version (and `package` for a renamed crate). Where any crate turns a dependency's
default features off, the root's entry does (`default-features = false`), and each crate that
wants them asks for `"default"` among its features; a crate cannot turn them off under a root
entry that has them on. A new crate or version: edit the root's entry, then `./scripts/buckify`.

## dependencies.json

Each entry, by name:

- `version`, and `url`, upstream's URL with `{version}` and `{file}` in it. A dependency we build
  ourselves (rusty-v8-android) has no `url`, and `./scripts/deps pin NAME FILE PATH` pins a file
  of it.
- `files`, the keys BUCK files name each file by (substituted for `{file}`); none is one file,
  key `""`.
- `license`, and `hosted: false` where the licence does not let us redistribute it (Apple's SDK,
  Microsoft's manifest, Android's SDK): those are downloaded from upstream.
- `group`: dependencies whose versions move together (`rust`), updated by the group's name.
- `version_in`: files that must name the version in quotes, which `./scripts/deps update`
  rewrites (rust-toolchain.toml).
- `check`: how `./scripts/deps outdated` finds the latest release, one of
  `{"github": "OWNER/REPO", "tag": "v{version}"}`, `{"npm": "PACKAGE"}`,
  `{"node": "MAJOR"}` and `{"rust": "stable"}`. The rest are looked at by hand.
- `about`: what it is for and where it is used, since JSON has no comments.

The lock pins each file by the URL it was downloaded from, its SHA-256 and size. A file whose
declared URL (after substitution) is not the one pinned is downloaded and pinned again, so a new
`version` or `url` is all a change needs.

## The CDN

Every file we may redistribute, those and every crate, Ubuntu package and PDFium repository, is
served from `https://be-deps.b-cdn.net/<sha256>`, the CDN in front of the Bunny storage zone
`be-dependencies` (`https://ny.storage.bunnycdn.com/be-dependencies/<sha256>`), and buck2
downloads it from there. A name that is its content's hash never changes what it points at, and
nothing deletes them, so every commit's pins keep working.

Before buck2 runs, `./scripts/verify`, `./scripts/ci` and `./scripts/buckify` pin what
dependencies.json declares and the lock lacks, then ask the CDN about every hosted file pinned
anywhere that it was not seen to serve before, and upload what it lacks
(crates/be-tool-bootstrap/src/deps.rs); under `--check` they fail instead. What it was seen to serve
is kept in `target/tools/deps/served`, so a checkout asks about each file once, all of them in one
parallel curl. Asking needs no key; only uploading does, so only a change that pins a new file
needs the zone's password, read as every tool's keys are (`be_lib_prompt::Saved`):
`BE3_DEPS_STORAGE_KEY`, `.deps-storage-key` at the checkout's root, or
`~/.config/be3/deps-storage-key`, and asked for at a terminal otherwise. In a cloud session the
proxy adds it, so any value does. The CDN does not cache an answer that a file is missing.

The sysroots' packages are resolved inside buck2, so new ones are pinned at the end of a verify
and uploaded at the start of the next.

## ./scripts/deps

- `lock`: what verify does before buck2, on demand.
- `update NAME [VERSION]`: moves a dependency, or every one in group NAME, to VERSION, or to the
  latest release its `check` finds, rewrites its `version_in` files, then pins and uploads.
- `outdated`: newer releases of each checked dependency, and what `cargo update` would change
  (cargo's own report, with what is available past the declared requirements).
- `pin NAME FILE PATH`: pins and uploads a file we built.
- `mirror`: asks the CDN about every hosted file, whatever `target/tools/deps/served` says, and
  uploads what it lacks.
- `check`: asks the CDN about every hosted file, uploading nothing.
- `url NAME [FILE]`: where a file is downloaded from, its SHA-256 and size, for a script.

Some versions are tied to others, which the entries' `about` names: wasm-bindgen's to the
wasm-bindgen crate in Cargo.lock, rusty-v8's to the v8 crate, chrome-headless-shell's to
Playwright's browsers.json, getopts' to rust-src's library/Cargo.lock, Zig's and the Zig
packages' to Ghostty's build. A new Ubuntu snapshot is `./scripts/deps update ubuntu-snapshot
SNAPSHOT`, then `./scripts/verify` to resolve the packages against it.
