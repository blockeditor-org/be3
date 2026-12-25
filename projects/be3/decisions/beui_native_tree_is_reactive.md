# beui-core's retained tree is built for beui's reactive layer

beui-core's retained nodes stay tied to beui-reactive: a node belongs to the scope that created
it and is released with it, handlers are reactive `Callback`s, the document keeps its watched
state (focus, viewport, measured sizes, preferences) as signals, and the frame loop flushes the
reactive graph.

## Why

The retained tree is not a separate product and nothing uses it without the reactive layer.
Making it independent would add a release hook, a second handler type and change notifications
that beui-view turns back into signals, all to serve a user that does not exist.

What does stay generic is the tree layer above it, beui-tree (`view!`, components, `Show`,
`ForEach`, `KeepAlive`), which builds any tree (`projects/be3/guides/beui/core.md`). The
document's concerns are structs of their own (`projects/be3/guides/beui/core.md`) for a small, well-named
surface, not for independence.

## Rejected

- A retained tree usable without reactive, with scope ownership, `Callback`s, the watched signals
  and the flush injected by beui-view.
