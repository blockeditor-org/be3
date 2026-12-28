# Dock bars stay apart from the layout tree

A tool bar is a `DockBar` of its own, with a placement (`DockBarPlacement`) kept by key apart from the
dock's tree. It does not become a stack of the tree attached to a node's edge, its place is not a setting of
the app's, and the shells' bars are not nodes on each display's area.

## Why

It was planned so that a dock would say less to those around it as things change. Counted over the
workspace, a text and a canvas, it says next to nothing now:

| What was done | Declared | Refreshed | Asked |
| --- | --- | --- | --- |
| A text at rest, 10 s | 0 | 0 | 0 |
| 20 keys into a text | 1 | 1 | 0 |
| Select all, then bold | 1 | 1 | 0 |
| A canvas panned, 10 wheel steps | 0 | 0 | 0 |
| A shape dragged, 30 moves | 0 | 0 | 1, and what is hosted looked up twice |

A declare is `Declare` from an app's dock, a refresh `Docks::refresh`, which took less than a microsecond.
Rewriting every bar's place, its drops and its saving in the protocol, the root and the shells would save
nothing at rest or on an edit. Switching and carrying tabs were not counted.

## Rejected

- **Bar places as an app's settings**, so that an app chooses whether its bars follow each other. It is a
  feature nobody asked for, and does not need the bars in the tree.
