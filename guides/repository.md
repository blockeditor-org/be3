# What is in the repository

The product, the tooling around it, and separate projects that build on it. VISION.md says why
each part exists.

## Crates

`crates/` is flat: every crate is `crates/NAME/`, its Cargo package is `NAME` (hyphens), and its
library is `//crates/NAME:NAME`, abbreviated `//crates/NAME`, with its other targets (`:test`,
`:bin`, `:module`, `:native`, ...) beside it. A binary may have its own name (`be` is built from
`be-tool-cli`). The prefix gives the family:

- `be-app-*`: the apps, each a manifest.json and an entry module; `be-app-example-*` exercise
  the platform and aren't apps a person uses.
- `be-type-*`: the block type module of the app of the same name; `be-type-bundle` holds every
  first-party type module by app id.
- `be-worker-*`: apps' workers (guides/adding_an_app.md, Workers): `be-worker-<app>` the
  messages the app and its workers exchange, which the app depends on, and each
  `be-worker-<app>-<worker>` a worker's `Work` and module, which only the module and the app's
  tests link.
- `be-sdk-*`: what apps are written with: the protocol (`be-sdk-api`) and its host half
  (`be-sdk-app-host`, which every host links, and `be-sdk-root`, which a root guest links to
  embed apps, with `be-sdk-beui-root` to draw its own surfaces with beui), the guest libraries
  (`be-sdk`, `be-sdk-beui`),
  the libraries apps link against and the test harness.
- `be-host-*`: be-host, split into crates that build in parallel. `be-host-base`,
  `be-host-stack`, `be-host-core` (the person's accounts, organizations, keys and what they
  share, as the block stack keeps them) and `be-host-server` (be-server on a thread, which tests
  start to sign in against) have no beui, and `be-host-services` (the Linux D-Bus services) and `be-host-programs` (the desktop's
  installed programs and icons) only beui's types; `be-host-runtime` runs apps for `be`'s host
  components, headless, and `be-host-audio` is the one place sound is played: the players of
  the apps be-host's root embeds, and the silent player of an app `be` runs;
  `be-host-desktop` holds the desktop hosts; `be-host-testing` and `be-host-tests` are its test
  harness and host tests.
- `be-root-*`: the root be-host runs (`be-root`), a guest on the apps'
  platform (guides/apps/runtime.md), and its parts
  (`be-root-accounts-ui`, the account picker).
- `be-block-*`: the block stack (guides/the_new_block_stack.md). `be-server-*`: the server and
  its account portal. `be-wasm-*`: running wasm guests.
- `be-sim`: the deterministic test host's scheduler, which steps guests in rounds
  (guides/test_host.md), and `be-sim-host`, the test host, which runs a root on
  be-host's runtime and its test server under them; only tests use them. They may use be-host's
  crates, which may not use them, so nothing a host ships links tokio's `test-util`.
- `be-lib-*`: libraries that know nothing of blocks, apps or beui. `be-lib-stable-hash` is the
  hash map to use where iteration order reaches output: be-tool-fix-rust-source
  (`hash_order.rs`) reports randomly seeded ones in the crates it lists. `be-lib-sha256` is
  how a tool writes a SHA-256 (lowercase hex), `be-lib-git` how it runs git for its output, and
  `be-lib-paint-accept` how `./scripts/verify` and `./scripts/test --update` accept paintings.
  `be-lib-test-pause` holds code a crate's own tests name between two awaits
  (guides/blocks/server.md, "Tests").
- `beui-*`: beui and what only beui uses. `beui-devtools` holds the development tools that
  watch a document paint (the paint verifier, the inspector's flashes), which beui-core reaches
  only through hooks. `beui-text-layout` holds shaped text (`Galley`) and line breaking over
  runs of many styles (`rich::RichLayout`), shaped through a caller's `Shaper`.
- `be-tool-*`: build, test and developer tools, including the bootstrap (guides/bootstrap.md),
  `be-tool-cli` (`be`), `be-tool-launcher` (runs any pull request on Android or the desktop) and
  `be-tool-paint-review` (the page for reviewing a pull request's paintings).
  `be-tool-storage` is the client tools upload to the Bunny storage zones with (be-server's
  backup and CI's upload step keep their own). `be-tool-re-storage` is the build server's cache and front end
  (guides/build_server.md).

Which family may depend on which is checked when a crate's BUCK file loads; the rules (be-wasm
at the base, under be-lib) are in buck/cargo/layers.bzl. Fix a violation by moving code or
renaming the crate into the family it belongs to, not by adding an exception.

## Separate projects

These depend on beui and the app system and live here so a change to either updates them in the
same pull request. They are not part of the core and are named without `be-`: `tabletop-*`
(guides/adding_a_game.md) and the deterministic-game app, `logicgame` and the logic-grid app,
and the scene-3d app.

## Unrelated

`cvl2` is a compiler for its own language that writes Minecraft datapacks. Nothing depends on
it.
