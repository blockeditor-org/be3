# Things on a canvas hold things

A frame holds what lies in it, and so may any other thing on a canvas later, without another change
of the format. Today a frame holds nothing: moving it leaves what is on it, and exporting it takes
whatever crosses it. A group is a mark (`Entity::group_id`) on things that lie side by side.

The block model has what this needs (`Placed`, `Document::removal`:
projects/be3/guides/blocks/content_types.md). Before the canvas is frozen
(projects/be3/plans/freezing_block_types.md, step 5).

## Design

- **One relation:** `Entity::children`, a `List<Entity>` on every entity, its order the order they are
  drawn in. A group is a shape of its own without a look or a size, its box worked out from what it
  holds. `group_id` goes.
- **Each thing has its own space.** `position` and `rotation` (`Placed`) say where that lies in its
  holder's, and `area` is its box in it, or a path's points. So moving a holder is one write, a resize
  writes `area` alone and leaves what is held, and an arrow, whose ends name what they are bound to, is
  worked out through the holders of both ends. A holder never scales: resizing a group writes what it
  holds. Reading applies a holder's turn, though nothing writes one yet.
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
  it holds. The edit that takes the last thing out of a group removes it.
- **Selecting:** a click takes the thing, a frame by its name or edge, and the group of a group's
  member; a double click enters it, at any depth. Of a holder and something it holds, both selected, only
  the holder moves.
- **Copy, delete, hide and lock** go for what is held too. Arrows bind to the copies of what came along,
  and otherwise to nothing.
- **Exporting a frame** takes what it holds, clipped to it. Nothing is clipped on the canvas.
- **Refusals are told once:** a removal of something another person has put more in meanwhile, and a
  drop or paste past the 30 levels a document nests.
- **What a shape says of itself** is whether it holds, and whether it takes things by the pointer: a
  group the first, a frame both. Everything else is the same for every holder.

## Steps

1. **Positions and points.** `center`, `points_frame` and points told as parts of the box go; `position`,
   `rotation` and `area` come, and a path has one form: points with ids in its own space, a pen's stroke a
   series. Everything still lies on the canvas itself. With it: a bound arrow no longer jumps as it is
   edited, a copied one binds to the copies or to nothing, and one is settled when a block it points to
   is deleted. Two people who move a line and bend it at once both keep what they did.
2. **`children` and groups.** Depends on: step 1.
   `be`, exported and imported files, and presentations' templates keep the nesting too.
3. **Frames** hold, take in and let go by the pointer, and export what they hold. Depends on: step 2.
   What a frame of a drag costs is measured before and after, with 1,000 things in the frame and with
   1,000 beside it; what is held is drawn beneath its holder's node, so that a drag changes one transform.
4. **The layers panel is a tree.** Dragging a row in or out leaves the thing where it shows.
   Depends on: step 2.
