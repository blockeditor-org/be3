# Things on a canvas hold things

A frame holds what lies in it, and so may any other thing on a canvas later, without another change
of the format. Today a frame holds nothing: moving it leaves what is on it, and exporting it takes
whatever crosses it.

The block model has what this needs (`Placed`, `Document::removal`:
projects/be3/guides/blocks/content_types.md). Before the canvas is frozen
(projects/be3/plans/freezing_block_types.md, step 5).

## Design

- **One relation,** `Entity::children`, which groups have (projects/be3/guides/canvas.md, "The model").
  A holder never scales. Reading applies a holder's turn, though nothing writes one yet.
- **A kind of holder a build does not know** is a locked dashed box with what it holds in place. So one
  that arranges what it holds writes the positions.
- **Inside** is what the pointer says: the topmost unlocked frame under it, where the press began for
  what is drawn and where it ends for what is dropped, on top of what is held there. Things carried
  together go together. The arrow keys and a resize change no holder. What comes without a press (a
  paste, a file, New) goes to the pointer, or else the middle of the view, and a paste with a holder
  selected into that.
- **A new frame** takes in what lies wholly within it of the holder it is drawn in, in one undo step
  that puts everything back at its old place in the order.
- **A group** takes nothing by the pointer, only by Group and Ungroup. Ungroup on a frame lets out what
  it holds.
- **Selecting:** a click takes the thing, and a frame by its name or edge.
- **Exporting a frame** takes what it holds, clipped to it. Nothing is clipped on the canvas.
- **Refusals are told once,** as for a group: a removal of a frame another person has put more in
  meanwhile, and a drop or paste past the 30 levels a document nests.
- **What a shape says of itself** is whether it holds, and whether it takes things by the pointer: a
  group the first, a frame both. Everything else is the same for every holder.

## Steps

1. **Frames** hold, take in and let go by the pointer, and export what they hold. What a frame of a
   drag costs is measured before and after, with 1,000 things in the frame and with 1,000 beside it;
   what is held is drawn beneath its holder's node, so that a drag changes one transform.
2. **The layers panel is a tree.** Dragging a row in or out leaves the thing where it shows.
