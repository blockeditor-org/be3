# What is left of the previews of blocks

Not begun: this says what was found, and where each change goes.

## An outer picture lists all that its inner ones were given

Goal: a kept picture goes, or is drawn anew, with anything a picture inside it was given, though that
picture is placed in it no more as the frame is taken.

- The stack counts only the block of each child it is told of (`StackEditors::show_children`,
  `Serving::given_shown`). It counts `ShownChild.given` as well, each as it stood for that picture:
  `Counted` needs a way to add what is given with how it was, one counted already as it stood otherwise
  becoming `UNKNOWN`, as `merged` has it.
- `Keep.shown`, the `shown` of `be3:stack`'s `given` and the half of `add_given` (be-sdk-root's
  `children/thumbnails.rs`) that gathers it go then. What is left finds the editors that drew the picture.
- The order needs care. `Children::settle` steps the renders before `tell_all` says what is shown, and
  `asked_given` asks the stack at once, as its editor may close next. A picture whose `given` was said since
  the last `tell_all` is not counted yet then. `keep_drawn` asks only after the host answered, by when it is.
- To check: `Turn::Rest` keeps the last frame an editor drew without asking `inner_waits`, so it may hold an
  older picture of a block inside it.

## One source for a block's head

Goal: no render more for a block whose newest content is not sealed yet.

- `given::now` answers the graph's `node.head`, which follows an open replica (`Graph::reported`);
  `thumbnails::head` asks the peer, its outbox included. Where they differ, `merged` makes `UNKNOWN` of the
  two, `write` keeps `UNKNOWN`, and `moved` asks once more.
- `thumbnails::head` answers the graph's for a block the mirror lists, and the peer's only for one it does not.
  `ThumbnailRead.head` is then the head that `previewed-heads` says.

## A small thumbnail is as sharp as its block

Goal: a card smaller than `THUMBNAIL_PIXELS` is not softer than what it pictures.

- `thumbnails::raster` always draws 384 pixels along the longer side, which a smaller place scales down. A
  thumbnail of something smaller is drawn at its own size, never scaled up.
- An image at 100 % shows its own texels.

## Every preview says its size, and what it cannot show

- Each kind's Preview view says its size, in one place of the SDK if it can be (640 by 480 for one that says
  none is in already), and a host test has one real app say it.
- Games draw their board as the person may see it, with no controls, once in deterministic-game for all of
  them; audio its name and length.
- A block on a presentation's slide is opened by the gesture that opens it elsewhere, if that does not fight
  with going on to the next slide; else the decision says why not.
- A kept picture that is current says its size as it is read (`Editor::wanted` from `kept.intrinsic` in
  `thumbnails::spawn`, which clears it), so the place neither jumps nor is drawn twice.
- A card says in one line which it is: its app stopped, it failed, it is locked, or it has no preview. A double
  click on a stopped one opens it, which starts it again. A missing block offers no Open.
- To go: `punch` in `EntityEmbed`; `resize` in manifests, `ChildStatus` and `ChildState`;
  `ChildMode::InPlace`; the live card in pan_and_zoom.md.
