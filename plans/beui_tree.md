# beui-tree: control flow for any tree

Depends on: none.

beui-tree is `view!`, `#[component]`, props, child slots and control flow, built on beui-reactive
and knowing nothing of documents. A new tree is cheap today: the mock DOM in
`crates/beui-tree/src/tests.rs` is about 80 lines (an element, a `SlotHost` and `child_type!`), and
`Show`, `Dynamic`, `Match`, `Keyed`, `ForEach`, `Loading` and `Errored` work over it. The goal is
that any tree written with these tags (the HTML core's DOM, beui's retained nodes, rich text spans,
a chat message's action rows, a 3D scene, a game's own GUI) gets the same basics and is as easy
to write.

## Done means

- **`KeepAlive` and `Kept` are beui-tree's.** Today they live in
  `beui-view/src/components/keep_alive.rs`, keyed by the native core's `NodeId`. A `SlotHost`
  gains detaching and reattaching a stored child, and a kept subtree is a paused scope plus a
  detached run, written once for every tree.
- **The macros name beui-tree, not `beui`.** `view!` and `#[component]` expand to
  `::beui::reactive` paths, so seven crates declare `extern crate beui_view as beui` (and
  beui-tree `extern crate self as beui`); a tree outside beui would have to call itself beui. The
  macros name `::beui_tree` (re-exported where needed), or take a `crate = path` argument.
- **A smaller type layer.**
  - The five `Count` types and their 20-case `Or` table collapse if they can, to exactly one
    child versus a run, with an absent fallback turning one into the other.
  - `macro_support`'s roughly 45 marker types are reviewed for which still pull their weight.
  - The error messages stay as good as they are.
- **beui-types holds no reactive types.** It needs beui-tree only for `IntoProp` impls (`input.rs`,
  `region.rs`, `text.rs`) that the orphan rule puts there. Those impls move to beui-tree or
  beui-view, or the types that need them move.
- **More trees in beui-tree's tests**, each with Show, ForEach, Keyed and KeepAlive:
  - a value tree whose children are not `Rc` nodes (rich text spans, or a message's action rows
    serialised to JSON);
  - an id-based tree (an ECS-like scene graph);
  - a tree rendered to a string on a server.
- **`guides/beui/core.md` has a section "Building a tree"** walking through the mock DOM.
