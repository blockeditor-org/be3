# An embedded block is a preview

A block on a canvas or in a text is always placed as `ChildMode::Preview`: a picture of it that takes no input. A
double-click, Enter while it is selected, or Open, in the canvas's selection bar and in the toolbar a finger's tap shows
over a text, opens it where a followed link opens.

A block in a text (`![Blue.png](…)`, a line of its own) shows as its picture alone, whatever its kind, with round
corners and no frame, name or button: the text is read as it would be printed. Its name is its tooltip and what a
screen reader is told. Only where it has no picture does a quiet fill have its icon and its name. It stands in place of
its line, at least a line high, and is never higher than one can see at once without the on-screen keyboard: what
would be gets narrower.

The caret stops at it with the block selected, which an outline laid over it shows. Once the caret goes into the line
from there (Left or Right), the line's text lies over the block from its top, on the text's background, and over what
follows where it is higher. In a text, moving the caret never shifts anything, so nothing about a block may change its
size as it is selected or gone into.

A picture that is an item's text (`- ![…](…)`), and two of them in a line, stay links in their
line. One in a code block is text as the rest of it.

## Why

- A live editor inside a canvas that pans and zooms needs to take over its placer's frame and bars, to have the
  press that entered it replayed, and a camera that matches across two apps. That is code in the host, the root,
  the framework and every canvas app, for a place most people work in seldom.
- It is a thing like any other on the canvas or in the text: selected by a press, moved and deleted with the rest,
  with no question of which of the two editors a press or a key is for.
- The block has its whole view to be worked in where it opens, with its own bars, at its usual size.
- To see the whole of a tall picture at once matters more than to see it from edge to edge.

## What it costs

- A game, a checklist or a drawing is not live within a canvas or a text: a task is ticked and a move is made in its own
  view, and the picture follows.
- Whether a list in a card is scrolled is not kept: its picture shows the block from its top.
- Its picture is drawn again when its block changes (projects/be3/guides/blocks/host.md, "Thumbnails"), a
  moment after.

## Rejected

- **An option for either way** ("Use direct editor" of a card, as there was): two behaviours of every card
  to explain, build and test, and all the code of a live one kept.
- **Some kinds live** (a checklist in place, a game): the same code kept for a few, and a press that does one thing on
  one card and another on the next.
- **A preview that hears presses**: it would be a live editor again, one with no focus.
- **A line that shows above its block** while the caret is in it, and an Open button within a selected block: both
  moved the text under the reader.
- **A card with a name around a block in a text**: more frame than content, where a double-click or a tooltip says what
  it is.
- **Pictures at https addresses shown in a text**: loading one tells its site who reads the text, and when. They
  stay links.
