# beui-types holds plain values, and depends on beui-tree to say how they become props

beui-types depends on beui-tree, and nothing it holds is reactive: no value in it carries a
`Callback`, a signal or a scope. A handler goes beside the value it is about, in the props of
what takes both (`WindowLayer` takes a `WindowSpec` and an `on_report`).

## Why

A value says itself how it becomes a prop (its `IntoProp` impls, `one_child_slot!(NodeId)`,
`NodeRef`, `Placed<P>`, `Children`, `Takes`), which is the direction the orphan rule prefers, and
beui-tree stays ignorant of beui, so any tree can use it. A plain value compares by its fields;
one holding a handler needs an equality that leaves the handler out.

## Rejected

- beui-tree depending on beui-types: every tree would pay for beui's values.
- A newtype per prop value in beui-view: a second form of each value.
- Moving `NodeId`, `NodeRef` and `Placed` out: they are beui-core's and the app runtime's
  identity, and the plain values' impls would stay anyway.
- Fewer of the macros' `By*`, `*Takes`, `ReadProp` and `HandsAValue` markers: each marks one
  `IntoPropValue` or `Takes` impl, which coherence needs. They are re-exported only so that
  compiler messages name them short.

Revisit a `beui-values` crate without `IntoProp` impls, which beui-tree would depend on, only if
building the engine crates without beui-reactive becomes worth a cost of its own.
