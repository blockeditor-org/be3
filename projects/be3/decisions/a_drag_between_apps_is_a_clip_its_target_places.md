# A drag between apps is a clip, which its target places

What an editor drags out of itself leaves as a clip (the clipboard's formats) with a label. The
root carries it and draws the label, but over the editor it came from, which draws it as any
drag of its own; the view under the pointer hears the point and the clip,
chooses the place on its own drop sites and draws its own preview, and answers a drop once with
where it put the item, or that it did not take it. A move is the target's to make: for a block it
asks the host for the one change that moves it. An editor's own items (a canvas's shapes) land as
a paste of the clip does, and the target then removes them from the block they came from, if it may
be edited: a crash between the two leaves a copy, never nothing. The source removes nothing. Files dragged in
from outside the host arrive the same way.

## Why

Every app reads the clipboard's formats already, so a drop is a paste at a point and an app in any
framework can take one. Only the target knows its places. One change made by one side cannot
half happen when the other side stops.

## Rejected

- **The rect chosen at every pointer move**, for the root to draw the item there: a message back
  for each move, and the root's picture a frame behind the target's own preview.
- **The source's picture carried under the pointer:** the source would have to keep drawing it, and
  it would be gone when the source stops. The label is enough beside the target's preview.
- **The source removing what a move took**, once it hears of it: a source that stopped leaves the
  item in both places, and it would have to hear what the target could take: a block it may not
  show, or pixels it could not read, stay where they were.
- **One undo for a move between blocks:** each block keeps its own undo, so undoing in the target
  takes the items out of it and undoing in the source brings them back there.
- **Handing every carry to the root as it is lifted:** a move that never leaves its editor would
  cross two instances for each point.
- **The keyboard carrying across apps:** stepping through the places of every open app has no
  order anyone could follow, and cutting and pasting the same clip does it already.
