# Verify builds only Linux and the apps' wasm

`./scripts/verify` compiles every first-party target on Linux and the apps' wasm. It does not
build be-host's web or Android targets, and CI does not either.

## Why

- Each would add minutes to every verify, which runs on every landing; verify's time is kept
  down on purpose (projects/be3/guides/performance.md).
- Few changes touch the web or Android paths. Whoever changes code those builds use checks
  them (`./scripts/buck build //projects/be3/crates/be-host:web`, `./scripts/buck run //projects/be3/crates/be-host:android`),
  and a regression that slips through is fixed when it is found.

## Rejected

- A compile-only check of the web and Android targets in verify or CI: it catches the
  occasional break, at the cost of every run.
