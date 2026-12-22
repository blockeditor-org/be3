# beui-tree: control flow for any tree

Depends on: none.

beui-tree is `view!`, `#[component]`, props, child slots and control flow, built on beui-reactive
and knowing nothing of documents. Any tree written with these tags (the HTML core's DOM, beui's
retained nodes, rich text spans, action rows as values, a 3D scene, a game's own GUI) gets the
same basics; `projects/be3/guides/beui/core.md` walks through building one, and beui-tree's tests build four.
What is left makes the type layer smaller and keeps reactive values out of beui-types.

## Decided

- **The `macro_support` markers stay.** The `By*`, `*Takes`, `ReadProp` and `HandsAValue`
  markers each mark one `IntoPropValue`/`Takes` impl, so coherence needs them; they are
  re-exported only so compiler messages name them short.
- **beui-types keeps depending on beui-tree, but holds no reactive values.** beui-types'
  values say how they become props (`IntoProp` impls, `one_child_slot!(NodeId)`, `NodeRef`,
  `Placed<P>`, `Children`, `Takes`), which is the direction the orphan rule prefers, and
  beui-tree stays ignorant of beui. Rejected: beui-tree depending on beui-types (every tree
  would pay for beui's values), newtypes per prop value in beui-view (a second form of each
  value), and moving `NodeId`, `NodeRef` and `Placed` (they are `beui-core`'s and the app
  runtime's identity, and the plain values' impls would stay anyway). Revisit a reactive-free
  `beui-values` crate that beui-tree depends on only if building the engine crates without
  beui-reactive becomes worth a cost of its own.

## Steps

2. **`on_report` out of `WindowSpec`.** `WindowSpec::on_report` (`beui-types/src/window.rs`),
   a `Callback`, is the one reactive value beui-types holds. It moves to what opens the window:
   the overlay's window props in beui-view's contract next to the spec, read by beui-core's
   `window/hosted.rs` where it calls it today. `unstyled::Window`'s `on_report` prop is
   unchanged for its callers. Touches beui-types, beui-view, beui-core,
   beui-components-unstyled and the direct `WindowSpec` users (`grep -rn "on_report" crates`).
   Done when: nothing in beui-types names `Callback`, `Signal`, `Memo` or a scope outside `IntoProp`
   impls and tests.
