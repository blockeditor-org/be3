# A list hands its rows on

A `VirtualList` gives a row that scrolled out of view to an item that comes
into it: the nodes, their scope and what they laid out stay, and only what the
item says changes. Every collection does so, with no option, and the row's key
is a signal by its type.

## Why

- Building and removing rows was the largest part of a swipe through a long
  list: a row is some tens of nodes, their effects and their text. Handed on,
  a row costs what differs between two items.
- One contract for every list. A list that could choose would need the other
  way kept and tested, and whoever writes a row would have to know which it is.
- The key is a `Memo`, which a component's body cannot read (a debug build
  panics), so a row that takes its key once does not get as far as a list.
- A row in use is not handed on: with the focus in it, a press or a drag from
  it, a layer open from it, or its text selected. The document asks that of
  what it holds already; only a text's selection says so itself
  (`TreeNode::keep_row`).
- What a row holds and its item does not say begins anew where it is kept
  (`Binding`, scroll, animation, async memo), through `on_handed_on`, not in
  each row. A test goes through every list of the demo and compares it with one
  never scrolled.
- Assistive technology is told ids of the item and not of the nodes, so it
  hears of one row leaving and another coming, never of one renamed.
- Three rows are made ahead, one in a frame, after a list first comes to rest:
  a scroll shows more rows than the list was opened with, and those were built
  in its first frames, where they were late.

## Rejected

- Keeping rows that left the view (`retained`): it cost memory and only helped
  scrolling back, which is now as cheap as scrolling on.
- The HTML core handing rows on: the browser ties focus, selection and
  hydration to an element, so an element stays its item's.
- Making the rows ahead in the first frame, which an opening would wait for.
- A rule in a guide that a key is to be read as a signal, with the plain key
  still there to be read.
