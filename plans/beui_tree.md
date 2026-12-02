# beui-tree: control flow for any tree

Depends on: none.

beui-tree is `view!`, `#[component]`, props, child slots and control flow, built on beui-reactive
and knowing nothing of documents. A new tree is cheap today: the mock DOM in
`crates/beui-tree/src/tests.rs` is about 80 lines (an element, a `SlotHost` and `child_type!`), and
`Show`, `Dynamic`, `Match`, `Keyed`, `ForEach`, `Loading` and `Errored` work over it. The goal is
that any tree written with these tags (the HTML core's DOM, beui's retained nodes, rich text spans,
a chat message's action rows, a 3D scene, a game's own GUI) gets the same basics and is as easy
to write.

The macros already name whichever of `beui`, `beui-documents`, `beui-view`, `beui-html` and
`beui-tree` the calling crate depends on (`resolve_tree` in beui-macros), so no crate needs an
`extern crate … as beui` alias. `KeepAlive` and the body of `Kept` are beui-tree's
(`beui_tree::keep`); each tree's `Kept` passes `keep::kept` a holder that shows a child it does
not own (beui's `Portal`, the mock DOM's `portal` element). That replaced the "detached run" this
plan first named: a takeover would put the child in two slots for a moment, which the DOM and the
retained tree's parents cannot hold, while a holder only changes what it points at. beui-tree's
tests build four trees (the mock DOM, action rows as values, an id-based scene graph, markup
rendered on a server), each through `Show`, `ForEach`, `Keyed` and `KeepAlive`, and
`guides/beui/core.md` walks through building one.

## Done means

- **A smaller type layer.**
  - The five `Count` types and their 20-case `Or` table collapse if they can, to exactly one
    child versus a run, with an absent fallback turning one into the other.
  - `macro_support`'s roughly 45 marker types are reviewed for which still pull their weight.
  - The error messages stay as good as they are.
- **beui-types holds no reactive types.** It needs beui-tree only for `IntoProp` impls (`input.rs`,
  `region.rs`, `text.rs`) that the orphan rule puts there. Those impls move to beui-tree or
  beui-view, or the types that need them move.
