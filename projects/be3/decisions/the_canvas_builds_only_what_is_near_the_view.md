# The canvas builds only what is near the view

The infinite canvas makes nodes and signals only for the shapes near the view: all of them where
they are no more than a fixed number, or at full size and closer, and otherwise the largest, none of
them tiny on screen. The others in view are drawn as stand-ins: their box, ellipse or line in their
own colours, many in one drawing. What a person is drawing, holding or editing is always built, in
the same frame. Everything else reads the document through the grid.

## Why

- A shape's nodes and signals take 43 KB, most of what a large board holds: a canvas of 10,000
  shapes ran out of an app's 1 GiB. Its content takes a sixth of that.
- With them built, a frame costs as much as there is in view: 14 ms for 8,000 small shapes, and
  0.3 ms as stand-ins.
- A shape's reach (stroke, wobble, labels) is known without its nodes: the grid keeps it for hit tests.
- What a pan or a zoom brings into view is built 30 shapes a frame, its stand-ins drawn until then.

- Small handwriting is still handwriting, so nothing is left as a stand-in at full size and closer.
- A block's app goes with its shape as it leaves the window around the view, a game or a video a
  person started too. That is to change (projects/be3/plans/feels_fast.md, step 4): one a person used
  is to stay, unseen and asked for no frames.
- One count holds for every board. With size alone as the rule, a board of a hundred things let go of
  its small shapes and previews as it was zoomed out, and started them again, the game's app too, as
  it was zoomed back in.

## Rejected

- An item for every shape when the canvas opens, as it was: opening took twice as long, and the
  memory grew with the board rather than with the view.
- Building what comes into view at once: a zoom over 10,000 shapes held a frame up for 530 ms.
- Nothing in place of what is not built yet: a zoom would show holes.
