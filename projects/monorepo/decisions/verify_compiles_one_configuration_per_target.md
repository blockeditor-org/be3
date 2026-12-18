# `./scripts/verify` compiles each target in one configuration and runs no clippy

`./scripts/verify` compiles every first-party target on `linux_x86_64` and `wasi_guest`:
what its tests build, and rustc's check pass over the rest. It does not typecheck other
configurations (Windows, macOS, Android, the web's wasm32, host wasi, beui's HTML core, release
copies) and does not run clippy; each can still be checked by hand
(projects/monorepo/guides/buck2.md, projects/monorepo/guides/build_server.md), and all of them at once by the broad check
(.github/workflows/broad.yml, projects/monorepo/buck/dev/broad.bxl), a workflow that runs only when dispatched
by hand: on no push or pull request, so it costs a change nothing. The web bundle
(`//projects/be3/crates/be-host:web-dist`) and the HTML core's tests are built by `./scripts/verify
--thorough` (projects/monorepo/guides/buck2.md, What verify builds), which `./scripts/deploy` runs first: in
December 2026 they were 1,110 of the 10,170 CPU seconds a verify took after an edit to
be-wasm-schema, so a change that breaks only the web's compile is found there or by the broad
check.

## Why

Each of those would be a second compile of every target, which doubled what a change cost,
and the build server is slow. Windows and the HTML core's libraries were once checked in
verify too, and dropped for the same reason.

## Rejected

- Typechecking the other configurations in verify: a second compile of every target.
- Running clippy in verify: a second compile of every target.
- Running the broad check on every pull request or push: the same cost, moved to CI.
- Building `:web-dist` and running the HTML core's tests in every verify (as until December
  2026): a third and fourth configuration of be-host's and beui's crates on every change.
