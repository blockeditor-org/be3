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

- **A smaller type layer.** Four counts are left (`CountOne`, `CountZeroOrOne`, `CountMany`, and
  `CountNone` for no fallback at all) and twelve `Or` cases; a missing `Show` fallback and
  `fallback=()` count as `CountZeroOrOne`, which `CountZero` duplicated. What is left to decide:
  - Whether `CountNone` goes. It is the identity a `Dynamic` or `Keyed` without a fallback needs;
    dropping it means the fallback traits map the body's count (`type Count<B>`), which in turn
    needs each count to carry its three joins as associated types: nine either way, so only worth
    it if it reads better in error messages.
  - `macro_support`: the `By*`, `*Takes`, `ReadProp` and `HandsAValue` markers (18) are named by
    no macro and no crate outside beui-tree. Each still marks one `IntoPropValue`/`Takes` impl, so
    coherence needs them; they are re-exported only so compiler messages name them short. Keep
    them unless a message is shown to read as well without.
  - The error messages stay as good as they are.
- **Open: beui-types and beui-tree.** beui-types depends on beui-tree (and through it
  beui-reactive), so every crate built on beui-types compiles both: the platforms, the renderer,
  the font crate, `beui-core`, `beui-runner` and the host crates that use beui's input values.
  What it uses:
  - `IntoProp` impls for its values (`input.rs`, `region.rs`, `text.rs`, `layout.rs`,
    `color/reference.rs`, `layer.rs`'s `OverlayAnchor` from a `NodeRef`) and `Counted` for
    `Phrase`;
  - slot impls that make its node vocabulary fit `view!`: `one_child_slot!(NodeId)` and
    `NodeRef` in `node.rs`, `Placed<P>`, `Children` and `Takes` in `tree.rs`;
  - a reactive value it holds: `WindowSpec::on_report`, a `Callback` (`window.rs`);
  - `RootScope` in `drag/spec`'s tests only.

  The orphan rule allows an impl of beui-tree's traits for beui-types' types only in one of
  those two crates, so "beui-types holds no reactive types" is one of:
  1. **beui-tree depends on beui-types** (or on a reactive-free part split out of it), and the
     impls move into beui-tree. The engine crates then build without beui-reactive, but the
     crate meant to know nothing of documents learns beui's values and node ids, and every
     other tree pays for them.
  2. **Newtypes** in beui-view for each value a prop takes. Every prop of a beui value would take
     the wrapper, a second form of each value for callers to choose between.
  3. **Move `NodeId`, `NodeRef` and `Placed`** into beui-tree or a crate between. `NodeId` is
     `beui-core`'s and the app runtime's identity too, and the plain values' `IntoProp` impls
     (colours, layout, text) would still have to stay, so this only moves part of it.
  4. **Keep the direction**: values say how they become props, which is the direction the
     orphan rule prefers, and beui-tree stays ignorant of beui. Only the reactive *value*
     goes: `WindowSpec::on_report` moves out of the plain spec (to what opens the window).

  Recommended: 4, and narrow this item to "beui-types holds no reactive values". Revisit 1, as a
  reactive-free `beui-values` crate beui-tree depends on, only if building the engine crates
  without beui-reactive becomes worth a cost of its own.
