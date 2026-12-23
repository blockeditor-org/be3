# An app's tests run as the wasm guest it ships as

An editor's tests, and those of beui-demo and the other crates that paint as apps do, are compiled to wasm32-wasip1 and run through projects/be3/crates/be-sdk-test-runner, the same runtime be-host opens an app with, with the app's own imports linked. Each crate's BUCK runs its tests in exactly one place: `app_tests` as wasm for these crates, `cargo_test(snapshots = True)` natively for the crates that run natively (be-host and its desktop, beui's engine), whose paintings show what they put on the screen: be-host's, how it composites a root's surfaces and the programs' windows, as it draws no UI of its own. See projects/be3/guides/testing_a_gui.md, 5.

## Why

- What the editor paints is then what the shipped app paints, not what the machine running the tests happens to have installed: beui shapes and rasterizes glyphs with the shaper, rasteriser and fonts it carries once compiled to wasm, so paintings compare exactly on any machine.
- A painting is compared wherever its test runs, so running a crate's tests in one place keeps one set of paintings.

## Rejected

- Building and testing an editor package natively by itself: an editor's tests mean something only as the wasm guest it ships as.

## Since

November 2026: every guest, the app tests included, now runs on V8 instead of wasmtime
(projects/be3/decisions/guests_run_on_v8.md); projects/be3/crates/be-sdk-test-runner is still the same runtime be-host opens an app
with, so the decision stands.
