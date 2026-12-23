# The beui facade is authoring only; the engine lives in beui-host

`beui`, the crate every program and editor depends on, has no features and carries no renderer, fonts, inspector, drive or platform. Those are in `beui-host`, which re-exports beui and adds the engine under `beui_host::native` for whatever runs documents (programs, demos, test harnesses, be-host). `beui-runner` is likewise depended on only by the engine and hosts. Editors reach the engine in tests through be-sdk-test or a beui-host dev-dependency. A program that opens a window of its own runs through `beui-host-window` (`main!`, `run`, `run_program`), which holds the native runner and the platforms and layers only it needs (winit, Android, space, XR), so beui-host and everything tested through it do not depend on them.

## Why

An edit to the renderer, fonts, inspector, drive, a platform or the runner then rebuilds no editor library.

## A crate outside beui spells beui as everyone does, without the components

`beui-documents` is the facade without the components (types, `reactive`, views, windows,
`native`; none of the engine), and `beui` re-exports it at the same paths. A crate outside beui
that builds no components may depend on it, only under the name `beui` (`package =
"beui-documents"` in its Cargo.toml) and never beside the facade
(`projects/be3/buck/layers.bzl`), so every item has one spelling in every crate:
`beui::Pos`, `beui::native::Context`. be-host does: it shows its root's surfaces in beui's
windows and draws no UI of its own.

Rejected: spelling beui's items by their defining crate (`beui_types::Pos`) everywhere, which
gives one spelling too but has every editor depend on beui-types, beui-view and the rest and
know which defines each item, and saves nothing more.

