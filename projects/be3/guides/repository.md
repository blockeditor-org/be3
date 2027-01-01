# What is in be3

The product, the tooling around it, and the games that build on it. projects/be3/VISION.md says
what it is all meant to become. projects/monorepo/guides/projects.md says what else the repository holds.

## Crates

`projects/be3/crates/` is flat: every crate is `projects/be3/crates/NAME/`, its Cargo package is
`NAME` (hyphens), and its library is `//projects/be3/crates/NAME:NAME`, abbreviated
`//projects/be3/crates/NAME`, with its other targets (`:test`, `:bin`, `:module`, `:native`, ...)
beside it. The build's own crates are in projects/monorepo/crates/ under the same names and
families (`be-tool-*`, `be-lib-*`), and be3's crates may use them. A binary may have its own name (`be` is built from
`be-tool-cli`). The prefix gives the family:

- `be-app-*`: the apps, each a manifest.json and an entry module; `be-app-example-*` exercise
  the platform and aren't apps a person uses.
- `be-type-*`: the block type module of the app of the same name; `be-type-bundle` holds every
  first-party type module by app id.
- `be-command-*`: the commands of the app of the same name, which `be` runs on a block
  (projects/be3/guides/adding_an_app.md, Commands).
- `be-worker-*`: apps' workers (projects/be3/guides/adding_an_app.md, Workers): `be-worker-<app>` the
  jobs its workers take and their answers, which the app depends on, and each
  `be-worker-<app>-<worker>` a worker's `Work` and module, which only the module and the app's
  tests link.
- `be-sdk-*`: what apps are written with: the protocol (`be-sdk-api`) and its host half
  (`be-sdk-app-host`, which every host links, and `be-sdk-root`, which a root guest links to
  embed apps, with `be-sdk-beui-root` to draw its own surfaces with beui), the guest libraries
  (`be-sdk`, `be-sdk-beui`), a child's dock hosted in a beui one (`be-sdk-beui-dock`), what an
  app says of its editors and block types (`be-sdk-descriptors`) and the manifest that declares it
  (`be-sdk-manifest`), the libraries apps link against and the test harness.
- `be-host-*`: be-host, split into crates that build in parallel. `be-host-base`,
  `be-host-stack`, `be-host-shipped` (the files shipped with the host, which it reads by path),
  `be-host-staged` (the staged apps' manifests, as the block stack and `be` find them),
  `be-host-grants` (what a host grants the instances its root spawns), `be-host-recorder` (records
  guests and replays them, and keeps the reports a person marks, projects/be3/guides/apps/runtime.md,
  Recording a guest and Reports), `be-host-core` (the person's accounts, organizations, keys and what they
  share, as the block stack keeps them) and `be-host-server` (be-server on a thread, which tests
  start to sign in against) have no beui, and `be-host-services` (the Linux D-Bus services) and `be-host-programs` (the desktop's
  installed programs and icons) only beui's types; `be-host-root` starts the
  root for whatever runs one (be-host, the test host, and `be`, which hosts a block with no
  display) and runs another beside it on a thread of its own (`aside`), `be-host-recording` is
  be-host with that recorder in it, as every native build but a deployed one runs it, and `be-host-space` hands the one
  that shows another's windows their pictures (projects/be3/guides/beui/space.md);
  `be-host-desktop` holds the desktop hosts; `be-host-testing` and `be-host-tests` are its test
  harness and host tests.
- `be-reports`: the root that shows those reports beside be-root.
- `be-root-*`: the root be-host runs (`be-root`), a guest on the apps'
  platform (projects/be3/guides/apps/runtime.md), and its parts
  (`be-root-accounts-ui`, the account picker, and `be-root-desk`, the desk it shows a session's
  windows and bars on).
- `be-block-*`: the block stack (projects/be3/guides/the_new_block_stack.md). `be-server-*`: the server and
  its account portal. `be-wasm-*`: running wasm guests.
- `be-sim`: the deterministic test host's scheduler, which steps guests in rounds
  (projects/be3/guides/test_host.md), and `be-sim-host`, the test host, which runs a root on
  be-host's runtime and its test server under them; only tests use them. They may use be-host's
  crates, which may not use them, so nothing a host ships links tokio's `test-util`.
- `be-lib-*`: libraries that know nothing of blocks, apps or beui. `be-lib-stable-hash` is the
  hash map to use where iteration order reaches output: be-tool-fix-rust-source
  (`hash_order.rs`) reports randomly seeded ones in the crates it lists. projects/monorepo's
  `be-lib-sha256` is how a tool writes a SHA-256 (lowercase hex), `be-lib-git` how it runs git
  for its output, and `be-lib-snapshot-accept` how `./scripts/verify` and `./scripts/test --update`
  accept paintings. `be-lib-audio-output` plays plain PCM on the device's output for any native
  program (be-host serves it to the apps as `be3:capabilities`' `audio`, and they decode with
  be-lib-audio-play), and `be-lib-directories` says where a program keeps its configuration,
  data and logs. `be-lib-test-pause` holds code a crate's own tests name between two awaits
  (projects/be3/guides/blocks/server.md, "Tests").
- `beui-*`: beui and what only beui uses. `beui-devtools` holds the development tools that
  watch a document paint (the paint verifier, the inspector's flashes), which beui-core reaches
  only through hooks. `beui-text-layout` holds shaped text (`Galley`) and line breaking over
  runs of many styles (`rich::RichLayout`), shaped through a caller's `Shaper`.
- `be-tool-*`: build, test and developer tools: `be-tool-cli` (`be`), `be-tool-launcher` (the
  Android app that installs be-host: projects/be3/guides/running/android.md, The launcher), `be-tool-paint-review` (the page for reviewing a
  pull request's paintings), and those that know be3's code (`be-tool-fix-rust-source`,
  `be-tool-local`, `be-tool-paint-compare`, `be-tool-drive`,
  `be-tool-replay`, `be-tool-frozen`). The rest are the build's, in
  projects/monorepo/crates/: the bootstrap (projects/monorepo/guides/bootstrap.md), verify,
  `be-tool-storage`, the client tools upload to the Bunny storage zones with (be-server's
  backup and CI's upload step keep their own), and `be-tool-re-storage`, the build server's cache
  and front end (projects/monorepo/guides/build_server.md).

Which family may depend on which is checked when a crate's BUCK file loads; the rules (be-wasm
at the base, under be-lib) are in projects/be3/buck/layers.bzl, and what be-host's platform crates may
not reach at any depth. be-host's crates implement be-sdk-api's interfaces, the ones it grants
apps, on purpose: they are its contract with its guests and know no GUI framework. Fix a violation
by moving code or renaming the crate into the family it belongs to, not by adding an exception.

## Games and demos

These depend on beui and the app system and are not part of the core: `tabletop-*`, named
without `be-` (projects/be3/guides/adding_a_game.md), and the deterministic-game app, and the
scene-3d app.
