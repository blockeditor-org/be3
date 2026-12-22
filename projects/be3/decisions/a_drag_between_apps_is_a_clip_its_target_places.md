# A drag between apps is a clip, which its target places

What an editor drags out of itself leaves as a clip (the clipboard's formats) with a label. The
root carries it and draws the label; the view under the pointer hears the point and the clip,
chooses the place on its own drop sites and draws its own preview, and answers a drop once with
where it put the item, or that it did not take it. A move is the target's to make: for a block it
asks the host for the one change that moves it, and the source removes nothing. Files dragged in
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
  block in both places, and two edits stand for one move.
- **The keyboard carrying across apps:** stepping through the places of every open app has no
  order anyone could follow, and cutting and pasting the same clip does it already.
