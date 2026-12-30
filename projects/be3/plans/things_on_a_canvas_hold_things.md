# Things on a canvas hold things

A frame holds what lies on it, and so may any other thing on a canvas later, without another change
of the format. Today a new frame takes in nothing that is there already, and exporting one takes
whatever crosses it.

The block model has what this needs (`Placed`, `Document::removal`:
projects/be3/guides/blocks/content_types.md). Before the canvas is frozen
(projects/be3/plans/freezing_block_types.md, step 5).

## Design

- **One relation,** `Entity::children`, which groups have (projects/be3/guides/canvas.md, "The model").
  A holder never scales. Reading applies a holder's turn, though nothing writes one yet.
- **A kind of holder a build does not know** is a locked dashed box with what it holds in place. So one
  that arranges what it holds writes the positions.
- **A new frame** takes in what lies wholly within it of the holder it is drawn in, in one undo step
  that puts everything back at its old place in the order.
- **Exporting a frame** takes what it holds, clipped to it. Nothing is clipped on the canvas.

## Steps

1. **Frames** take in what lies within them when they are drawn, and export what they hold. What a frame of a
   drag costs is measured before and after, with 1,000 things in the frame and with 1,000 beside it;
   what is held is drawn beneath its holder's node, so that a drag changes one transform.
2. **The layers panel is a tree.** Dragging a row in or out leaves the thing where it shows.
