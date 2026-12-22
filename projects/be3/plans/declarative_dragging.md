# Declarative dragging across apps

Depends on: none at the plan level; see each step.

Every drag in beui that moves an item is a description of where it can end up: drop sites give
candidates, and unstyled's board does the rest (choosing, the floating item, snapping, the
preview, keyboard moves, Escape, edge scrolling and showing the drag to peers). That is built
within an app (projects/be3/decisions/beui_drags_are_reachable_places.md, projects/be3/guides/beui/components.md; the
spec language is beui-types' `drag/spec.rs`). What is left is drags that cross apps, on the
root's router, so that a drag between editors is as declarative as one inside an editor.

## Today

The root carries a block between apps (projects/be3/guides/apps/host_services.md): an editor asks to drag
one (`ShellMessage::DragBlock(DragStart)`, `Editor::drag` in be-sdk-beui); be-sdk-root's
`Windows::start_drag` starts be-lib-input-router's `start_drag` on the layer of that app holding
the press, whose press ends cancelled; the router reports what the carry does over each layer
(`Drag::Over`, `Left`, `Dropped`), which `Windows::take_dragged` hands to the view there that
takes a drag (`Embedded::drop_site`: the main view, or a dock view framed for the content), with
the modifiers that say what a drop does. The editor reads the drag as a point and a block
(`EditorHost::drag`, a `BlockDrag`) and answers only whether it takes it
(`EditorState::accepts_drag`), which sets the cursor. It carries one block, the source never
hears what the target did with it, and the app's own board plays no part.

## The design

- **An app view is an `Into` candidate on the root's carry.** The root only chooses the view;
  the app runs the same board over its own drop sites from there. A drag-over carries the
  pointer and the payload; the app's board chooses among its candidates, draws its own preview
  from its sites' `over`, and answers whether it takes the payload and the rect it chose, so the
  root glides the item there on release. The events carry only points, rects and opaque ids
  (projects/be3/guides/apps/host_services.md). A site may name an optional node, which `Into` nesting and the
  inspector want.
- **The payload is a clip.** It uses the clipboard's typed formats (`Clip`, `ClipFormat`, refs
  translated wherever a clip crosses), so a block, several, or an editor's own items (a canvas's
  shapes) cross the same way, and a drop is a paste.
- **The target answers the source.** On drop the target says what it did (moved, copied,
  refused), which the root passes back to the source as its commit or put-down.
- **Nothing is written before release** (projects/be3/decisions/tentative_edits_wait_for_release.md): the
  source holds a tentative removal while a move is carried; peers see the drag as presence.
- **The pressing pointer.** The carry names the pointer that pressed in the sending view
  (mouse, pen or a finger), which be-lib-input-router's `start_drag` takes; be-sdk-root still
  gives it the mouse.

## Steps

1. **Drag-over and drop carry the payload and the board's answer.** Replace `DragStart`,
   `BlockDrag` and `EditorState::accepts_drag` with a cross-app carry: the source starts it with a clip
   (from `DragSource`'s `Carry`, so an app's own drag can leave it), the root's router routes it
   as today, and each app view it is over feeds it to that app's board as a carry arriving from
   outside, as an `Into` region. The app answers accepted and the chosen rect; the root glides
   the item there on release and puts it back home on Escape or a refusal. A carry started by a
   second pointer names that pointer. Done when: a host test drags a block from the files pane onto a
   canvas and sees the canvas's own preview while over it, and one where Escape puts it back;
   projects/be3/guides/apps/host_services.md and projects/be3/guides/beui/components.md describe the carry. Only the
   root's path changes, be-host's own UI being gone. Crates: be-sdk-api, be-sdk, be-sdk-beui,
   be-sdk-root, be-lib-input-router, beui-components-unstyled.
2. **The files pane's tree and tiles on the board.** `styled::Tree`'s `reorder` becomes a drop
   site whose folder rows are `Into` candidates zoned to their middle, and the tree's own
   hit-testing and parting (unstyled `tree.rs`'s `drag_over`, `part`, `gap_before`) go; the
   tile grid's `drag_over` likewise. `Reorder` stays, on the primitives and `Parting`
   (projects/be3/decisions/beui_reorder_stays_over_drop_sites.md). The PR reports the lines each site had
   before and has after: a drag that ends up longer is a sign the spec language is missing
   something, so fix the language, not the site. Done when: the file tree's drag tests pass on the
   board, and a block from another app drops into a folder through it. Depends on: step 1.
   Crates: beui-components-unstyled, beui-components-styled, be-app-file-tree.
3. **Between blocks.** An item dragged into another block of a type that takes it (canvas to
   canvas, list to list) moves on a plain drop and copies with a modifier; without write access
   to the source it copies. The source holds a tentative removal; on drop the target writes the
   insert first and the source then commits its removal, so a crash between the two leaves a
   copy, never nothing (projects/be3/decisions/beui_a_move_between_drop_sites_is_the_apps.md). Done when: a host
   test moves a shape from one canvas to another and copies one with the modifier. Depends on:
   step 1. Crates: be-app-infinite-canvas, be-sdk-beui.

## Not decided

Decide each when a site needs it:

- **A site that comes or changes mid-carry.** Specs, and what decides them, are read at the
  lift, so a site mounted mid-carry gains no places until the next one, and a site whose content
  changes underneath (a peer removes a pane) keeps its old candidates.
- **Rows a `VirtualList` has not built** have no rects. Either `slots_in` uses its estimates, or
  containers answer "where would a child of this size go between each pair" themselves; a
  wrapping grid needs the latter.
- **Size in a different container.** An item carried into a narrower list keeps its home size
  until it lands; accept a one-frame correction unless it shows.
- **Moving a row between lists without rebuilding it**, as a `Kept` under one `KeepAlive`
  around both (projects/be3/guides/beui/core.md): when a caller rebuilding rows is too slow.
- **`Between`** (blending between discrete states): only if a drag needs it.
