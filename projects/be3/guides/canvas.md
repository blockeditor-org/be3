# Canvas

The infinite canvas is a 2D vector and raster editor. Its camera is its own
(projects/be3/guides/pan_and_zoom.md). Like every format, its format is
not frozen (projects/be3/guides/frozen_formats.md). projects/be3/plans/deferred/canvas.md has the work left.

## Where the code lives

- `projects/be3/crates/be-type-infinite-canvas`: the block type (projects/be3/guides/type_modules.md).
  `src/canvas.rs` is the model and its operations, `src/raster.rs` the pixel
  model.
- `projects/be3/crates/be-app-infinite-canvas`: the editor (`CanvasRoot`).
  - `root/state.rs`: `CanvasState`, the per-viewer state (tool, profile,
    selection, styles, the current `Gesture`, binding and snapping) and every
    edit the editor makes.
  - `root/entities.rs`: `Entities`, one set of memos per entity, handed out by
    `watch(id)` and dropped when nothing watches it, plus a grid of 256-unit
    world cells for hit testing, for the entities the stage shows (`shown`)
    and for the canvas's extent. Read an entity once with `get_untracked`,
    `near_untracked` or `among_untracked`, which make no memos, and never
    every entity in a gesture. What a frame holds is kept and drawn on that frame's
    plane (below). Groups are among its `ids` alone: they have no
    nodes and are never hit. It also holds the draft (below), listed last.
  - `root/canvas.rs` the stage: a node for each entity near the view or
    edited, built over several frames when there are many, and
    `root/stand_in.rs` what is drawn for those not built, too small or too
    many to be (`Entities::shown`); `root/input.rs` pointer and keys; `root/overlay.rs` handles, guides and peers.
  - `root/sketch.rs` and `rough.rs` what an entity draws; `freehand.rs`
    strokes; `root/text.rs` text and labels; `root/export.rs` copy and export;
    `root/raster.rs` and `raster.rs` the Raster tools.
  - Chrome: `root/mode.rs` (profiles), `root/style.rs`, `root/sidebar.rs`,
    `root/toolbar.rs`, `root/selection_bar.rs`, `root/layers.rs`,
    `root/menu.rs` (the frame's menu and the context menu),
    `root/actions.rs` (every action and its shortcut), `root/touch.rs`.

## The model

`Canvas` holds `entities`, a `List<Entity>` in paint order, the dot grid, the
last profile used and the raster palette, which is written once, as the canvas is
made (`Canvas::with_entities`). An `Entity` is one shape; its
`shape` decides how the general fields read (`CanvasEntity`, from
`CanvasReader`, is the plain form the editor passes around). Every part of the
style is its own field, so concurrent restyles of different fields merge.

- Each entity has a space of its own: `position` and `rotation` say where that
  lies, and everything else of it is in it: its box (`area`), or its points,
  whose box is worked out and never stored. A path's points are a list with ids,
  their handles said from the point, and a pen's stroke a series of steps (`PenStep`) that
  `Extend` appends to, each from the sample before, in whole parts of `stretch`:
  `CanvasEntity::pen` picks one no larger than a 32nd of a screen point at the zoom
  that the stroke is drawn at, so it takes about 4 bytes a sample at rest. Nothing
  rewrites steps in the middle: what erases a part of a stroke is to make new strokes of the
  rest and remove the old one. `PenStep` says how tilt or time would be kept beside them. `stretch` says where the points lie in that space, so they
  stay as they were drawn. So a move writes `position` alone, a resize `area` or
  `stretch`, and a move, a resize and two bends made at once all hold. A turn is
  about the middle of the box, so it writes `position` too, and one of a turn and
  a move made at once is lost. The editor reads and sets the box on the canvas
  (`CanvasEntity::transform`, `set_transform`) and asks for points with
  `world_points` and `world_stroke`; set a new size and middle in one
  `set_transform`, as setting the middle by itself is a move.
- `position` and `rotation` are the fields that belong to a holder (`Placed`), and
  no other can be added once the canvas is frozen: whatever else a kind of holder
  is to know of what it holds is a plain field that names the holder, or its own.
- A stored number that is none, or too large to work with, reads as one that can be
  drawn (`CanvasEntity::settled`), for `CanvasReader` and `Entity::view_in` alike.
- A kind of shape added later says its box in `area`, or is made of `path`, `stroke`
  and `children`: a build that does not know it draws a dashed box there or
  around those (`CanvasReader::around_unread`).
- An arrow's end stays bound to what was deleted, and lies where it last showed:
  undo, or a removal refused, has it follow again. Bound to nothing there, it is free.
- An entity holds others in its `children`, drawn right after it in that order.
  Its space lies in its holder's, so moving a holder writes one `position`,
  and what it holds is hidden and locked with it (`is_hidden`, `is_locked`; the
  fields `hidden` and `locked` are its own). A `CanvasEntity` keeps what its
  holder makes of it (`CanvasWithin`), so everything it is asked or told is on
  the canvas, whatever it is in. `Canvas::ids` walks all of them, a holder before
  what it holds; `Place` moves some into another holder where they show.
- A group (`CanvasShape::Group`) only holds: its box is worked out from what is
  in it, by `CanvasReader::entity` alone, and resizing, turning or styling it
  writes its members. The edit that takes the last thing out of a group removes
  it. Two people who group the same things at once, or each take one of the last
  two out, leave an empty one: nothing that reads the canvas tells of it, and the next
  edit that moves or removes something beside it, or in what is beside it, removes it
  (`Canvas::empty_beside`).
- A frame holds what lies on it, and takes it by the pointer (`Entities::frame_under`:
  the topmost unlocked one there): what is drawn where the press began, what is
  dropped where it ends (`landing`), what is pasted or added where it goes, and with
  one holder selected a paste into that (`paste_place`), but for what the clip was copied
  from and what it was pasted as. It lands on top of what is
  held there. What is let go in the frame it was pressed in, as beside its own, over whose edge it
  hangs, stays in its own as long as it touches that. A drag outlines the frames that would hold what it carries. A new frame takes in
  what lies wholly within it (`Entities::lying_in`) of what it is drawn in itself. While it is drawn it goes
  right below the lowest of that, so it never covers what it takes in, and on top while there is
  none. A member of a group stays in that, and the arrow keys and a resize
  change no holder. A copy goes beside what it is of, but into no group. Ungroup lets
  out what a frame holds. Resizing a frame leaves what it holds in place; among
  others that are resized with it, that goes along with its top left corner.
- On the stage each frame that holds something has a plane (`Plane`), one node
  beneath which what it holds is drawn, the frames in it with theirs, so dragging it
  moves that node alone. `EntitySignals::drawn` is the entity on its plane and
  `Entities::get` on the canvas. Nothing that a held entity's memos read may tell where
  its frame is, not even one that comes out the same: all it holds would look
  again in every frame of the drag. What a group holds is on the plane the group is on;
  the frames' names and the overlay are on the canvas itself, above all of it.
  A holder never scales what is in it, nor clips it.
- A frame's background, outline and dots are drawn at the frame's own place in the order
  (`FrameItem`), so they cover what is listed below it, which is neither picked, written in, painted on, bound to nor erased
  there: whatever asks what is at a point asks `CanvasState::shown_at`, the topmost first. Its dots are counted from its corner and go along with it, a node for each
  square of them (`GridTileItem`) whether in view or not; past 400 squares, a frame of more than about 15,000
  units each way at the usual spacing, it has none until a view from farther away spaces them wider. A canvas with a frame
  has no dots outside.
- The layers panel is the same nesting as a tree (`Entities::nested`), what lies on top first. It shows
  and sets what is selected on the canvas (`select_all_of`): a row in a group enters that. A
  row dropped among others or into a holder takes what is selected along in one `Place`
  (`CanvasState::placing` says whether it may), so all of it stays where it shows. Its rows
  are asked for by the thousand, so they read `Entities::named`, never `watch`.
- Selected are the things themselves, a group as one (`selected_entities`); its
  members are what is styled, resized and turned (`selected_members`). A click
  takes the outermost group below the one entered, a double click goes one in and
  Escape one out.
- What is put into a holder is written onto the canvas where it shows and then moved into
  that: with the holder removed meanwhile only the move is refused, and nothing is lost.
- Removing a holder takes what its remover saw in it (`Document::removal`): with
  more put in meanwhile it stays, and the canvas says so (`note_kept`). What the same
  edit moves out first is named as leaving, so if that is refused, both stay. What is
  locked is never removed, nor what holds it: the rest of a group goes, and only that
  is cut or carried to another canvas (`Entities::leaving`). A document
  nests 30 deep: a group, a drop or a paste past that is refused with a notice, and the
  thing stays in what held it, or lands on the canvas itself. Where two
  people's edits come to more together, what is too deep lands right above the
  nearest holder it fits beside, its `position` as it was written, so nothing is
  lost but it may show elsewhere.
- Frames and raster layers stay as upright as what holds them (`normalized_entity`).
- A block on a canvas (`CanvasShape::Block`) is a picture of it (`ChildMode::Preview`) with no title or
  edge, a thing like any other: it lies in the order of its card, turns, fades and is resized. Its node is
  kept while the canvas shows the block (`Kept`), so a card put on another plane, which is another item
  there, shows its picture in every frame. A double-click, Enter or the selection's
  Open button opens it where a followed link opens
  (projects/be3/decisions/an_embedded_block_is_a_preview.md). `Entity::area` says what its box means:
  the picture lies whole in it (`geometry::fitted_whole`), so its shape need not be the block's. A block's
  and a raster layer's corners keep its shape unless Shift is held and its sides are free, and one of
  them in a selection sets that for all of it; other things the other way about (`resize_keeps_shape`); a double-click on a handle gives the box the block's (`fit_to_block`).
  What the canvas draws where the picture goes is `Beneath`: the colour of a page under it, as no app paints
  one, nothing under an image, and while there is no picture its blur or a box with the block's name.
  Of its `style` only `opacity` is read. An export draws an image block's picture and any other block as that
  box: what pictures of a block a device has differs, and an artifact has to come out the same on each.
- A block added or dropped gets a box about the point it went to, `NEW_BLOCK` large
  (`add_blocks`, one for each block of a paste or file drop; a dropped
  file's block is of the type the host's types say takes it,
  `Editor::create_child_of_file`, known by its type once the host lists it; a
  picture's box has the picture's size at once, `StoredFile.picture`) that
  `size_new_cards` fits once to the size its block wants, scaled down to fit 640x480
  (`fitted_size`), on the device that added it alone. That is known once its editor has drawn it. From then on
  only a person changes it. The boxes of one add, paste or drop are added in one undo
  group (`Adding`) that the size each box takes joins, committed once every one
  has it or at the canvas's next other write, so the add is one undo step. A
  size told after the canvas wrote something else is a step of its own; one
  told after an undo or redo ended the group is not written.
  An empty canvas tells 420x240 as its own size; one with content, its
  content's bounds.
- Edits go through `InfiniteCanvasOperation` and `Canvas::edit_in`. A profile
  write is never undone (`Canvas::undoable`).

### Old canvases

What is saved does not say all of how it looks: the sizes behind S, M, L and XL, dashes, arrowheads,
the outline a stroke gets from its pressures, the lines a `seed` makes by hand, where in its box a block's picture lies. The test
`an_old_canvas_looks_as_it_did` holds those, so that a canvas saved before keeps its look. Colours may
change.

### Raster layers

A raster entity keeps its pixels in a `Grid<[u8; 4]>`, which merges concurrent
edits per pixel. Its bounds may start anywhere, so a paint made during a
peer's resize lands where it was painted, and one the other side cropped away
is a conflict. Pixels are not in `CanvasEntity`; read them with
`Canvas::raster` or `Entity::raster`, which share the grid's tiles; `rgba_bytes` copies
them out row by row.

At natural size one pixel is one world unit. `Update` moves and scales a layer
like any shape (scaling its pixels); only `Resize` changes the pixel count,
keeping world units per pixel and changing `area` so the pixels stay put.
A copy is `be3/canvas-items`: the entities in the canvas's JSON, naming the
canvas they came from, whose content a paste reads for the pixels of raster
layers (`CanvasState::rasters_from`), so the clip stays small. The JSON holds no
block ids: the canvas and every block the entities name (the block shown, each
component's schema, and the blocks and databases component values name, in the
order `CanvasEntity::blocks_mut` walks them) travel in the item's refs, so the
host can translate them, and a paste fills them back in that order, refusing a
clip whose count does not match. Beside it go
`be3/blocks` for the blocks the entities show, a PNG of the selection the PNG
exporter makes only when a paste asks for it (`ExporterOf::once`), and the text
of text items.
A paste of entities that show blocks waits for `paste-blocks`, and leaves out
those the host refuses.

## Profiles

`CanvasProfile` is Prototyping (default), Vector or Raster. The profile is the
viewer's (`CanvasState::profile`); `Canvas::profile` only remembers the last
one, read once on open (projects/be3/decisions/canvas_profile_belongs_to_the_viewer.md). The frame's menu
switches it, and the Mode bar, which starts hidden. Each is what a template of the manifest makes: Mockup,
Vector drawing and Raster drawing, which has a layer to paint on (`CanvasRoot::create_block`).
An empty canvas opens with its profile's tool: the pen in Vector, the pencil in Raster. One last used in
Raster opens with its raster layers fitted, past 100% too, as Fit all does there (`Opening` in `root/state.rs`).

- Prototyping: a style popover in the selection bar, hand-drawn new shapes, no
  frame tool, no snapping (projects/be3/decisions/canvas_prototyping_has_no_snapping.md).
- Vector: the inspector, clean shapes.
- Raster: the pixel tools and the raster panel.

`Tool::belongs_to` picks each profile's tools; one letter picks a different
tool per profile (R is a rectangle or a pixel rectangle). New shapes take the
viewer's last style, kept per profile. Whole-pixel snapping is per viewer and
profile, on by default only in Raster.

In Raster a drawing tool paints into the topmost raster layer under the
pointer, or starts a new layer centred on the press. Each layer draws as one
texture, rebuilt only when its `raster` memo changes, with a pixel grid once
a pixel is `GRID_MIN_CELL` points across.

## Line binding

A path's `start_binding` and `end_binding` name a shape and an anchor in its
unit square. `CanvasEntity::follow` resolves each bound end whenever the
canvas is read, stopping `BINDING_GAP` short of the outline; the point stored is
where the end was left. An edit that lets go of an end, or removes what it is
bound to, writes it where it shows (`Canvas::without`, `path_changes`), and a
copy stays bound only to what is copied with it. In the editor a
line's `held` memo reads the memos of the shapes it follows, so an end moves in
the same frame as its shape. Ctrl (Cmd on a Mac) keeps an end free.

## Drawing

Every shape has a clean and a hand-drawn look. `rough.rs` is a port of
rough.js seeded by the entity's `seed`, fixed when its gesture starts.
`root/sketch.rs` turns an entity into a `Sketch`, cached until its
`SketchKey` changes.

A freehand stroke is a perfect-freehand style outline (`freehand::stroke`)
following its pressures. Every length is a multiple of the stroke width in
world units, so a stroke scales with the zoom. The stroke being drawn is a
`LiveStroke`, cut into 48-point pieces so a new sample repaints only the
tail. A mouse or finger gets pressures from `freehand::Ink`, from speed in
screen points per millisecond of sample timestamps, so they do not depend on
the sample rate, frame rate or zoom. They are kept like a pen's, and nothing says which they
were: every stroke is drawn the same way from what it holds, which is decided.

An entity's text is painted with its shape (`text::WrittenText`, which the export
uses too): a text area takes ten times the memory of a shape. Only
one being edited here or by a peer has a text area over it, and one with
what only an area draws, such as a list, a quote, code or a link
(`text::is_plain`). The one being edited syncs live through `LiveText`. Turned
text is drawn upright only while edited (`text::text_turn`).

A new text box (the Text tool's click or drag, a double click on the empty
canvas, Add text) is a draft: an entity of this canvas's own that `Entities`
lists with the written ones (`set_draft`), so it is drawn, hit, selected and
edited in place like them, while nothing is written and peers see nothing.
`CanvasState::redrafted` turns what the editor writes to it (a fit, a style)
into changes of the draft. The first keystroke, composition or paste writes it
(`write_draft`, from the text area's sync) in an undo group the typing joins,
committed once the text has laid out (`keep_draft`), so the box and its first
typing are one step. A draft left empty when editing ends, or the canvas
closes, leaves nothing behind; a written text left empty is removed. Peers'
presence leaves out the draft, and copying a selection skips it.

## Gestures

A gesture that makes something writes it as it goes, so peers see it: a shape
drawn out, a stroke through `Extend`, a raster stroke, a duplicating move's
copies. `CanvasState::open_writes` brackets it as one undo step. A
gesture that chooses one result (`Gesture::chooses`: moving, resizing, rotating,
dragging a line's end or bend, the eraser's dimming) holds its writes in a
tentative gesture (`open_hold`), as do the sidebar's value controls while one is
dragged or typed into (`drag_value` follows their `ValueDrag`, `type_value`): every view of the block on
this device previews them, and so does every peer, whose replica shows the
holder's layer on top of what it holds (projects/be3/guides/type_modules.md, Peers preview
held layers): a move, a resize, a rotation, a line's end or bend and a scrubbed
value all reach peers frame by frame, with bound lines, z-order and layout
following, until the release writes them as one undo step. `commit_writes` commits both; Escape, a second finger or
another tool calls it off with `cancel_writes`, leaving nothing written or to
undo. A second finger does so only of what draws or erases, and takes over from one that pans: what
the select tools move or select (`Gesture::selects`) keeps its finger
(projects/be3/guides/pan_and_zoom.md, Gestures). The eraser drops its held dimming on release and writes the removal alone.
When the replica ends the hold (an undo mid-drag), `gesture_ended` lets go of
the drag.

Moving the selection is a drag board carry (`root/carry.rs`;
projects/be3/guides/beui/components.md, Drag and drop): a press on the selection begins
`Gesture::Move`, and the surface's `DragSource` lifts it once the press passes the
threshold, or Move in the palette lifts it from the keyboard (Space stays the
host's, a held Space panning: `lifts_on_space(false)`; listed only while something unlocked is
selected and the tool selects, `can_lift`) and the arrows step it. The
arrows also nudge a selection not carried, by the same world unit (ten with
Shift), each nudge an edit of its own; a carry is the move a screen reader hears
place by place, that Escape puts back, written once when dropped. While the
board carries the selection, the canvas's own keys and commands wait, so nothing
deletes or reselects what is carried. The
canvas is a `free(..).unbounded()` site whose place is the world point under the
pointer, over a tool bar of the canvas in a window of its own too (`Carry::kept_in`),
applied to the move through the hold; the board's drop commits it, and
a put-down (Escape, a cancelled press) drops it. While the board carries a move
the release leaves it to the board, and `gesture_ended` puts the carry down. Out
of the canvas's view it leaves as the `be3/canvas-items` a copy makes, and shows
at home meanwhile. Another canvas shows the room it takes under the pointer
(`root/arrival.rs`) and takes a drop as a paste there (`paste_items`); a plain
drop then removes the items from the first canvas, if that one may be edited. The
surface is an edge scroller: a carry held in its band pans the camera, and the
site chooses again as the camera moves. The carried move goes through the hold
like any other, so peers preview it from their replicas, as they do a resize.

## Input

- Cursor, Box select and Lasso select (`press_select`, the one place that says what
  their presses begin). The last two drag around things whatever they are pressed on, by any
  pointer, so they show no handles; a press that stays selects what is under it. The cursor
  selects, moves and resizes: a mouse or pen acts as it presses, and drags a box from the
  empty canvas. A finger waits (`Gesture::Finger`): lifted, it taps (`tap`); dragged, it moves
  what can be moved there, or else pans the canvas and throws it (`settle_finger`); held still, it
  drags a box from there (`hold_still`), marked around it until it moves. What is locked, what
  covers the whole view and isn't selected, and all of a canvas that is only read are the canvas
  to it.
- A finger opens no menu on the canvas. The context menu (a right click, Shift+F10, the Menu key,
  a pen's barrel button) is only about what was clicked, and all in it is in the frame's menu
  too. That menu holds what no bar offers in every profile; the selection bar, the few used
  most of what is selected, each shown only where it can be done.
- Pen: a canvas opens on Cursor with no tool chosen (`CanvasState::chosen`), but for an empty one in Vector
  or Raster, which opens with the pen or the pencil chosen (Profiles).
  While none is, a pen draws, with the pencil in the raster profile, and a
  finger or a mouse has the cursor (`tool_for`); in a canvas that is only read, a pen
  has it too. A tool the person chose, Cursor too,
  is what every press uses, except that in the pen tool a finger has the cursor once a
  pen has been seen. The eraser end erases. The surface's `every_sample` is on while a pen that draws waits for a
  press (with no tool chosen, while the last pointer over the canvas is a pen) and through a stroke (off for any other gesture), so the host already
  keeps every sample in the frame a stroke starts in.
- Touch: the dock's Ignore touch button is the this-device display setting
  `canvas_touch` (projects/be3/decisions/touch_off_toggle_instead_of_palm_rejection.md). A
  finger it ignores is told of by beui (`on_finger_refused`), and the editor's
  frame tells the root (`ShellMessage::TouchIgnored`), which shows one notice with
  a button that turns touch on, unless a pen has been in reach since it started
  (`be_sdk_root::settings::touch_ignored`); the canvas does nothing for it.
- Web: the pen tool keeps every coalesced sample and draws the predicted tail
  without storing it (`beui-platform-web`).
- Wheels, trackpads and two fingers move the camera through `PanZoom`; the canvas
  handles none of them, and hands `camera.key` the keys it has no use for.

## Export

`root/export.rs` is the canvas's two exporters (projects/be3/guides/apps/editor.md,
"Exporting"): `png` makes an image block and `svg` a plain file block, from
`ImageExport` settings (scale, background, and the items: what was selected,
what one selected frame holds, clipped to it, or none for the whole canvas). Frames' backgrounds are
drawn in their place among the rest, without their outlines, names and dots. Of what lies on
such a frame without being in it, which the canvas shows there, the dialog says how much is
left out. Each reads the
canvas through a `CanvasReader`, the entities and the graph's labels without
the document a `CanvasState` needs, and draws in the colours of the theme in
its `ImageExport` settings, which the Export dialog sets from the host's
(`be_sdk::host_preferences`) when it opens. Re-makes use the stored theme, so
every device makes the same bytes for an artifact; none reads its own theme.
There is no direct Copy as PNG or SVG: the Export dialog's clipboard
destination does that. It reads the same sketches as the canvas. SVG writes
paths, text as `<text>` with a
`<tspan>` per run, and raster layers as pixelated PNG images. PNG paints into
an offscreen beui context and rasterizes on the CPU
(`beui_paint_raster::rasterize`, vello_cpu drawing what beui-renderer-wgpu
draws with vello_gpu), since an app cannot read pixels back from the GPU;
raster layers are upscaled nearest-neighbour first because that rasterizer
samples bilinearly.

## Testing and benchmarks

- `projects/be3/crates/be-type-infinite-canvas/src/tests/`: merges and operations.
- `projects/be3/crates/be-app-infinite-canvas/src/tests/`: the editor through be-sdk-test;
  `src/tests.rs` has the helpers that open an editor in each profile, drive it
  and a peer, and build one of every shape. `join_session` puts two editors'
  stores in one session and `relay_session` hands one what the other relayed
  and submitted (be-sdk-test's `ContentStore::join_peer`, `take_relayed`,
  `receive_relayed`), so a peer previews held gestures as a device's replica
  would; `sync` hands over written edits alone. Paintings show raster layers
  blurred, since beui-paint-raster draws a mesh's texture bilinearly.
- Tests that a pan, zoom, drag or pen move repaints no other entity
  (`panning_and_zooming_paints_no_entity_again`,
  `dragging_one_entity_wakes_only_that_entity`) guard the per-entity memos, and
  `opening_and_selecting_build_nothing_for_what_is_out_of_view` that there are
  none for what is out of view.
- be-host's canvas tests (dock bars, menus, a canvas inside a canvas) are in
  `projects/be3/crates/be-host-tests`.
- `//projects/be3/crates/be-app-infinite-canvas:example-canvas-bench` times open, pan,
  zoom, drag and ink on 100 and 10,000 shapes, the drag of a frame with 1,000 in it or beside it (`frame`),
  the drag of 300 with words in them (`notes`) and a pan and zoom over 100 frames (`frames`); the suite's
  `app-canvas-and-text` times a pen line in be-host (projects/be3/guides/performance.md).
