# The bootstrap

Every script in `scripts/` is a few lines of `sh` that runs `projects/monorepo/crates/be-tool-bootstrap`:
`./scripts/buck`, `test`, `verify`, `ci`, `deploy`, `setup` and
`switch` are `bootstrap buck ...`, `bootstrap test ...` and so on. It is
everything that has to happen before buck2 can build: installing buck2,
picking the build server and, behind an HTTPS proxy, running the relay that carries buck2's calls
to it (projects/monorepo/guides/build_server.md), the build id,
retries, cutting buck2's output down, and keeping
Cargo.lock and third-party/rust/downloads.bzl in step with the manifests (the
lock step, below). Nothing can
build it at that point, so it is a prebuilt release, and nothing is compiled
on the machine that runs it, except on the cargo route under Recovery.

Where code belongs:

- before a buck2 command, or deciding what it builds: `projects/monorepo/crates/be-tool-bootstrap`;
- after a buck2 command, reading what it built: `projects/monorepo/crates/be-tool-verify` for
  `./scripts/verify` and `./scripts/ci`, which runs each `verify_report` too, and the deploy
  target's command for `./scripts/deploy`, each built for this machine in that same command
  (projects/monorepo/guides/buck2.md), except for
  `./scripts/test`, which only prints the output `buck2 test` wrote into its
  event log, or under `--update` what each test's action kept and the
  snapshots it accepted, so the bootstrap does that and nothing is downloaded
  to run it;
- inside an action on a worker: a tool the action depends on, built by buck2.

A command is one buck2 invocation, which the bootstrap runs, but for `./scripts/verify` and
`./scripts/ci`, which run one for each of their rounds (projects/monorepo/guides/buck2.md, What verify builds), and
`BE3_BOOTSTRAP=source` (below), which builds the bootstrap first.

Every question the bootstrap or a tool after the build asks at a terminal goes
through `projects/monorepo/crates/be-lib-prompt`: a menu moved with
the arrow keys, a line of text checked as it is entered, and a secret, shown as
`*`. `be_lib_prompt::Saved` is a key that comes from an environment variable, a file
at the root of the checkout or `~/.config/be3`, or else is asked for and saved
there. Without a terminal nothing is asked, and the caller says which variable
to set.

## The release

`scripts/internal/pins` pins the bootstrap itself, as `name='value'` lines that
both the stub and the bootstrap read; buck2 and cargo, which the bootstrap
downloads, are third-party dependencies like any other (projects/monorepo/guides/dependencies.md).
`./scripts/setup` installs the Ubuntu packages each projects/PROJECT/ubuntu_packages.txt lists,
a package a line. `bootstrap_sha256_<triple>`
is the SHA-256 of each platform's binary, which is also its name at
`https://be3-ci.b-cdn.net/bootstrap/<sha256>`.
`scripts/internal/bootstrap.sh` downloads the one for this machine into
`target/tools/bootstrap-<sha256>/`, checks it against the pin on every run (a
file there that does not match is downloaded again), and runs it.

`//projects/monorepo/crates/be-tool-bootstrap:dist` is the release for Linux, macOS and Windows on
x86_64 and arm64, in the release profile, laid out as
`<triple>/bootstrap(.exe)`. Building it again gives the same files (lld-link
gets `/Brepro`, and a Windows release writes no PDB, whose paths differ on every
link: projects/monorepo/buck/toolchains/BUCK), so a pin says whether the checkout's release is the
one published.

## Changing it

Edit the crate, then run it from source: `BE3_BOOTSTRAP=source
./scripts/buck ...` has the pinned release build `//projects/monorepo/crates/be-tool-bootstrap:bin` for
this machine and run that in its place, so a command costs two buck2
invocations. Only `./scripts/ci --bootstrap DIR` builds `:dist`, and compares each
binary with its pin on a worker, which downloads nothing while they match. Six
release builds, four of them for Windows and macOS, cost about 600 actions for a
crate that seldom changes, so nothing else builds them; after changing it run
`./scripts/ci --bootstrap DIR` to see it build for every platform.

CI publishes the release; nothing is published by hand. On a pull request
from this repository that changes what the release is built from (the paths
`BOOTSTRAP_INPUTS` names in .github/workflows/ci.yml), CI runs
`./scripts/ci --bootstrap DIR`, which has that comparison keep each binary
whose hash is not pinned, so only a changed release is downloaded;
`projects/monorepo/crates/be-tool-verify` writes those into `DIR` under their SHA-256 and
rewrites their pins. The `publish-bootstrap` job uploads them to the be3-ci Bunny zone, and the
autofix job, which waits for it, pushes the new pins to the pull request. A
name that is its content's hash never changes what it points at, and nothing
deletes them, so every commit's pins keep working.

Every commit is verified with the release pinned before it, so whatever that
release passes to, reads from or writes into the tree (verify.bxl's parameters and the
manifest it prints, test.bxl's parameters and its
`target<TAB>directory` lines, each directory holding `log`, `status` and
`changed/` as projects/monorepo/crates/be-tool-run-test's `--record` writes them (for a test
that makes snapshots, as its project's snapshot compare's `--record` copies them), test.bxl's
`names` lines,
be-tool-verify's flags, the names in scripts/internal/pins,
build-info.json's path and keys, env vars) has to keep working with it, or that
commit's verify fails. Renaming one takes steps, each landing after CI pins
the release built from the step before: first the bootstrap speaks the new name
while the tree accepts both, then the tree drops the old one. Or, in one step, the
pull request adds `bootstrap_from='cargo'` to scripts/internal/pins, which has every
script build the checkout's own bootstrap with cargo and run that (Recovery, below), for a
person as for CI; the commit in which CI pins the release that run published removes the
line (projects/monorepo/crates/be-tool-verify's bootstrap pinning). A value the
release writes that nothing in verify checks, such as how build-info.json's fields are
merged, changes in one step: until the new pin lands
that branch's builds carry the old value, so deploy a branch, the one check on
it, only after the pin. A directory the
release writes into needs a tracked file to keep it in a checkout until a
release that no longer writes there is pinned.

## The lock step

`bootstrap lock [--check]` (projects/monorepo/crates/be-tool-bootstrap/src/lock.rs) is what
buckify's action cannot do without the network, and needs no particular host:
it brings Cargo.lock up to date with the Cargo.toml files, as `cargo update
--workspace` does, and pins each crate it names in
third-party/rust/downloads.bzl (projects/monorepo/guides/buck2.md). `./scripts/verify`,
`./scripts/ci` and `./scripts/buckify` run it before buck2, which reads those
`downloads` from the start;
it does nothing when `projects/monorepo/buck/rust/lock.sha256` is the hash of what it reads (the
root and `projects/*/crates/*/Cargo.toml`, Cargo.lock, the `downloads`, the cargo
release), which takes no cargo, and under `--check` it fails instead of
writing. Otherwise it runs rust-toolchain.toml's cargo, downloaded once into
`target/tools/cargo-<version>/` from the `cargo` dependency's `<triple>.tar.gz`
(projects/monorepo/guides/dependencies.md), with its own `CARGO_HOME` under
`target/tools/` and the bootstrap itself as its `RUSTC`, answering only `-vV`,
which is all cargo asks when resolving. Each crate new to Cargo.lock is
downloaded from crates.io, checked against Cargo.lock's checksum and pinned with
its size, then uploaded to our CDN before the downloads name it
(projects/monorepo/guides/dependencies.md), and the hash is written last. `projects/monorepo/crates/be-lib-crate-pins` reads and
writes the `downloads` for it, and the members index (projects/monorepo/buck/rust/members.bzl)
that the bootstrap checks against the crates under projects/*/crates/ before buck2 runs.

`bootstrap buckify [--check]` (projects/monorepo/crates/be-tool-bootstrap/src/buckify.rs,
`./scripts/buckify`) runs the lock step, then `projects/monorepo/buck/rust/buckify.bxl`, which
generates the crates' facts in one buck2 command, then writes them into the
checkout as `./scripts/verify` does (`be_lib_crate_pins::generated`). When the
bxl fails it runs it once more with projects/monorepo/crates/be-tool-buck built by cargo inside
the action (projects/monorepo/guides/buck2.md). Moving
rust-toolchain.toml's channel is `./scripts/deps update rust VERSION`, which moves
it and every Rust component together.

## Recovery

When the release cannot be had (the CDN is down, `scripts/internal/pins` has no
release for this machine, or curl is missing), build the crate with cargo:
`BE3_BOOTSTRAP=cargo ./scripts/buck ...` (any script), or `bootstrap_from='cargo'` in
scripts/internal/pins, has `bootstrap.sh` run
`cargo build --locked --release -p be-tool-bootstrap --target-dir
target/tools/bootstrap-cargo` and run that binary in the release's place. It
needs rustup, which reads the toolchain from rust-toolchain.toml, and
crates.io, and takes a few seconds once built. The workspace's Cargo.toml and
Cargo.lock still build this one crate, though cargo builds nothing else here;
the manual broad check (.github/workflows/broad.yml) builds it the same way to
see that this keeps working. `--locked` refuses a Cargo.lock out of date with the manifests, so after
changing one, run the lock step with the binary built before
(`target/tools/bootstrap-cargo/release/bootstrap lock`). The binary finds the checkout from its own path,
so `target/tools/bootstrap-cargo/release/bootstrap COMMAND ...` runs it too.

A cargo build is not byte for byte the release `:dist` builds, so nothing it
makes is a pin: pins come only from CI (above).

buck2 is downloaded by the bootstrap, from our CDN and then GitHub's release.
When both fail, fetch it by hand: `./scripts/deps url buck2 buck2-<triple>.zst`
prints the CDN's URL and the SHA-256 (the hash of the `.zst`; the same file is at
`https://github.com/facebook/buck2/releases/download/<version>/`), and
decompress it with `zstd -d` to `target/tools/buck2-<version>/buck2`
(`buck2.exe` on Windows), executable.
The bootstrap uses whatever executable is there without hashing it.
