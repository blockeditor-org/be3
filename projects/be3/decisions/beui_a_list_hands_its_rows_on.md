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
  panics), so a row does not read its key once by oversight. Nothing catches
  `get_untracked` in a row's body: what it reads there stays the first item's.
- A row in use is not handed on: with the focus in it, a press or a drag from
  it, a layer open from it, or its text selected. The document asks that of
  what it holds already; only a text's selection says so itself
  (`TreeNode::keep_row`).
- What a row holds and its item does not say begins anew where it is kept
  (`Binding`, scroll, animation, async memo, a text field's caret and undo, an
  embedded child's state), not in each row. A test goes through every list of
  the demo and compares it with one never scrolled. What only the row knows of
  is the row's to reset in `on_handed_on`: its own signals, a `StoredCell` or
  `store`, a `create_timer` under way, the caret and undo of a text area whose
  document the row made.
- A row's animations finish before it is handed on, as finishing may act on the
  item ("fade out, then delete it"). All else is reset after the key is set and
  before any effect runs, so each effect runs once, and with nothing of the
  last item.
- A list inside a row keeps its own rows' state when the outer row is handed on:
  only the list a row is in hands it on.
- Assistive technology is told ids of the item and not of the nodes, so it
  hears of one row leaving and another coming, never of one renamed.
- Three rows are made ahead, one in a frame, after a list first comes to rest:
  a scroll shows more rows than the list was opened with, and those were built
  in its first frames, where they were late. A list that is empty or fits makes
  them once it has grown.

## Rejected

- Keeping rows that left the view (`retained`): it cost memory and only helped
  scrolling back, which is now as cheap as scrolling on.
- The HTML core handing rows on: the browser ties focus, selection and
  hydration to an element, so an element stays its item's.
- Making the rows ahead in the first frame, which an opening would wait for.
- A rule in a guide that a key is to be read as a signal, with the plain key
  still there to be read.
