# Pan and zoom

Pan and zoom is an app capability (`capabilities.pan_and_zoom` in the
manifest, guides/apps/editor.md, Pan and zoom). An editor with it draws a world at a
position and scale, but the camera is the host's: the editor is handed it and
asks to move it, and never keeps an offset or zoom of its own
(decisions/pan_and_zoom_camera_belongs_to_the_host.md). So the same editor
works in a tab of its own and as a card on another editor's canvas without
knowing which; a zoom means the same whether it came from the editor's `+`
button or a wheel over the card. `crates/be-app-example-pan-zoom` is the
reference editor.

## What the editor is given and asks for

`editor.canvas()` and `editor.scale()` are signals the framework writes before
every frame (`beui::reactive::CanvasView`, a plain `{origin, scale}`). An editor
never told its view fills its space at a scale of one. It moves the camera by
asking: `editor.pan(delta)`, `editor.zoom(factor)`, `editor.zoom_at(factor,
anchor)`, and `editor.reveal(rect)` to centre a rectangle of its world. Anchors,
the `room` of `editor.fit`, and the points the pointer and drops give are in the
frame's points.

It names the node its content is in once, `editor.content(&node_ref)`; the
framework reports that node's rectangle as insets after every layout. That is
how the host knows what rectangle to pan and zoom and read gestures over, so a
wheel over the editor's sidebar is not a wheel over its content.

It names its `Canvas` the same way, `editor.name_canvas(&node_ref)`, and
`editor.canvas()` is the camera in that canvas's own points (be-sdk's
`EditorCore::canvas`: the host's view less the canvas's corner), which is what
the `Canvas` takes. After every layout of the app's document the framework finds
the canvas again through the node ref (`follow_canvases` in
`crates/be-sdk-beui/src/editor.rs`, the document's `on_laid_out`) and, if it
moved, hands the new view at once, so the document lays it out again before it
paints or takes a press: a sidebar appearing beside the canvas, as on taking the
frame, leaves the world where the host's camera shows it. A point the pointer
gives is in the canvas's points once the canvas's corner is taken off it, and
`editor.canvas_rect()` is that corner's rect: it changes in the same layout as
`editor.canvas()`, so a conversion never mixes a new camera with an old corner
(the PDF, the map, the games). Don't take off `editor.placed()` or
`content_rect()`'s corner: those follow the content, which reports a frame
later, and don't fold a measured rect's corner into a view either. A layer drawn
over the canvas with no view of its own is in the canvas's points when it starts
at the canvas's corner; subtract `canvas_rect()`'s corner from rects in the
frame's points to draw them there.

## Fitting

What to fit is the editor's; keeping it fitted is the host's.
`editor.keep_fitted(|| Some(fit))`, called once, declares a `Fit`:
`Fit::World` (content laid out inside the world: image, map, games),
`Fit::Area(rect)` (a rectangle of the world: a PDF page), or `Fit::Centre`
(the world's centre at scale one: the infinite canvas's origin). It sends
`ViewChange::KeepFitted` only when that changes, and the host re-fits in the
same frame whenever the content band, the world or the chrome changes, with
nothing round-tripped through the editor (`FitArea::fit` in be-sdk-api, never
above scale one, shared by be-host's camera and be-sdk-test's). It returns a
`Fitting` whose `fit()` fits it again, and makes that the frame's
`editor.zoom-fit`. `editor.fit(world, room, max_scale)`
(`crates/be-sdk/src/editor_state/fitting.rs`) is a one-off move instead; an
editor whose fit is its own hands it to `editor.fit_with(..)` (the canvas's fit
all, the logic grid's return to the origin).

The host's camera stops following the fit once moved by anything - a wheel, a
pinch, a pan-drag, or the editor's own `pan`, `zoom` and `fit` - until
`Fitting::fit()` sends `ViewChange::Fit`. `moved` is remembered per block while
be-host runs (not in the view block), so a block reopens where the person left
it, or fitted if they never moved it. It follows only while the editor has a
frame and its chrome drawn; placed on a canvas, `fit()` is a single
`editor.fit` through the camera it is placed in.

## Zoom controls

The editor writes none. For an editor whose manifest declares `pan_and_zoom`
(be-sdk hands it the manifest's `EditorHost::capabilities`), the be-sdk-beui
frame registers `editor.zoom-in`, `editor.zoom-out` (by `unstyled::ZOOM_STEP`,
the `+` and `-` keys' step), `editor.zoom-reset` and `editor.zoom-fit` (enabled
once the editor keeps a fit or hands one to `fit_with`), so the palette lists
them, and `be_sdk_beui::ZoomBar` shows them on a dock bar: out, the zoom (which
resets it), in, and fit. `editor.zoom_actions()` hands them to a menu of the
editor's own.

## Gestures

Wheel, pinch, and middle- or space-drag over the content are the host's, read
once for the outermost view under the pointer, so a wheel over a block being
edited inside a canvas moves the canvas, not both. beui hands them to the
outermost `Interactive` on the hit path whose finger claim pinches (`takes`, `FingerClaim::pinching`) within an area holding the point,
ahead of the app view's input forwarder, so the app never sees them; the
`Camera` claims its content rectangle less the floating chrome (dock bars) the
editor reports. `capabilities.pan` picks which: `TwoFinger` (default), `None`,
or `OneFinger`, which adds a plain drag. A trackpad's two-finger scroll and pinch
are that wheel and pinch on the web too (guides/beui/platforms.md, Input). Only the editor can tell that drag
from one on its own content, so the press goes to the editor, which calls
`editor.pan_drag()` when it pressed on nothing; the host then cancels the
pointer in the editor and pans until release. A finger on a rectangle the
editor reports as `drawing` while canvas touch is off pans nothing
(guides/canvas.md, device input).

A beui view with no host to hand it a camera (a standalone canvas, the demo's
stage) composes `beui::unstyled::PanZoom`, which reads the same gestures and
reports a camera its caller owns ([beui/components.md](beui/components.md), pan
and zoom). An editor on a host never keeps a `PanZoom` of its own.

## Who owns the camera

`BlockFrameView` (`crates/be-host/src/compositor/editors.rs`) shows one block's
editor. The camera is `Viewport` in the `Camera` component
(`crates/be-host/src/compositor/editors/camera.rs`), which `BlockFrameView` and
`DockTabSurface` wrap their view in. Whether a view has one depends on how the
block is placed:

- **A frame of its own** (a tab, a child placed with its own chrome through
  `TabFrame`, or the dock tab holding a joined editor's content): it keeps a
  `Viewport`, remembered per block. The content rectangle is centred on the
  content area plus the pan (`Viewport::shown`), so a resize keeps the middle
  of the world in the middle. The content area is the view less the insets
  the editor last reported (`frame-report.content`), so on a resize the host
  computes the new view itself in the same frame; only a change of the
  editor's own insets lags a frame.
- **Placed by a parent** (a card on a canvas, or a child that took the
  parent's frame): it keeps none. It is told the rectangle the parent placed
  it at and that rectangle's scale over its intrinsic size, and every pan or
  zoom it asks for goes to the nearest frame above that owns a camera
  (`CameraOwner`), never through the parent. That is why zooming while focused
  into a card moves the canvas under it. Under a root (guides/apps/children.md,
  Under a root) the root works that view out itself and asks for a
  pan-and-zoom editor's screens with it (`screen-request.view-frame`,
  `Embedded::set_view`), so the app lays the view out against the content its
  frame shows, as be-host asks for its own editors' screens with the view its
  camera shows. Under a root an
  editor with a frame of its own is shown through a camera of the root's
  (be-sdk-root's `camera`,
  decisions/a_roots_camera_is_the_host_camera_for_its_editors.md): it hears the
  editor's moves (`change-view`, held until the camera shows, as be-host's
  `HeldChanges` holds them) and takes the gestures over its content, and
  tells the editor the view with its scale the same way, at once.
  Its gesture area is be-host's: the content area less the frame report's
  `floating` rects, read where the window has the pointer whichever layer the
  router handed the input to, so a gesture over a card is anchored on the
  canvas. It follows `capabilities.pan` (`host.editor-of`'s `pan`), and on an
  editor's `pan-drag` it cancels the press the editor held (a touch's `cancel`,
  or `pointers-cancelled` for the mouse) and pans until its release. A placed child without pan and zoom
  is scaled by the host instead: laid out at the assigned size and rendered at
  the rectangle's scale, with input mapped back.

A child that has taken the frame keeps the whole frame as its view, so a pan
changes what it draws, and it should change in the same frame as the canvas
under it. The parent's answer saying where the child sits arrives only after
the parent draws, so the host does not wait: beui marks each `Embed` inside a
panning `Canvas` (`Document::panned_by_canvas`), the app reports those
children as `follows_view`, and the host maps the child's last rectangle from
the view sent at the serial that placed it to the view it is about to send
(`view_rect` on `HostChild`; guides/apps/runtime.md, "Frames and pacing"). The
host's view is in the frame's points while the canvas reads the camera in its
own, but the editor's canvas is handed the host's view less its corner (above),
so a world point shows where the host's view puts it and the mapping holds.
Under a root the root keeps the canvas's camera (be-sdk-root's `camera`) and does the
same: each settle publishes where every camera looks (`camera::looking`), and a child
taking the frame that follows the view is asked for its place mapped from the view its
placer laid it out against to that one (`PlaceAsk::shown_placement`), its view (its whole
place, never clipped, so its world stays put however little of it shows) and its frame's
content alike. The view reaches it through the root's host and the content in its screen
request, which can arrive a frame apart (plans/host_as_platform_adapter.md, 4g7g2e).
A card needs none of that: a pan only moves its rectangle, so the host moves
its last texture.

## Drawing through it

An editor hands its `CanvasView` to `<Canvas view={...}>`
(`crates/beui-view/src/components/canvas.rs`, node in
`crates/beui-core/src/base/canvas.rs`, and `crates/beui-core-html/src/canvas.rs` on
the HTML core). Each `CanvasItem` carries a rectangle in world coordinates mapped
through the view (`origin + point * scale`), and the view's origin is in the
canvas's own points on both cores: the items move with the canvas as any node's
children do, so a scroll or a sidebar carries the world along and asks nothing of
the canvas. An editor's canvas gets the host's camera that way through
`name_canvas` (above); a canvas whose camera is its own (one under `PanZoom`, whose
handle's `view` is in its content's points; Settings' display arrangement, fitted to
its displays inside a scrolled page; the video timeline's scroll) builds its view
from its own size and offsets alone. Never fold a measured rect's `min` into a view:
that follows the layout a frame late, and inside a scroll the measure and the view
chase each other.

Placing is not transforming: text in an ordinary item keeps its size, so an item
that should grow with the zoom reads `scale` and sizes itself (the pan-zoom
example's cards), and is laid out and painted again on every frame of a zoom.

`<CanvasItem scales=true>` is transformed instead: laid out in the canvas's
own units inside a scaled space (`Rects::set_scaled_space`,
`Group::Scroll { scale, .. }`), so a pan or zoom changes only that space's
transform, nothing is laid out or painted again, and damage is the canvas
viewport by the group's identity. Its text is laid out at the document's scale
whatever the zoom, so it wraps the same at every zoom. During a zoom the
glyphs are stretched (`Document::set_canvas_raster`, `Zoom::raster`;
`Galley::pixels_per_point` records the density they were rasterised at), and
once the scale has held for 150ms they are rasterised again at the new scale,
repainting without relayout (guides/beui/text.md, Layout scale and raster). Hit testing goes through each space's scale
(`Rects::get`), so pointer events, `TextGeometry`, selection handles, the IME
area and anchored menus all work inside one, in its own units with `pos` in
the window's. Only an `Interactive` takes a press; an item that only draws is
transparent to the pointer, and `pointer=false` lets presses through even its
`Interactive`s (how the infinite canvas edits text only when asked). An
embedded `ChildBlock` sits in an ordinary item.

## The whole frame, and staying transparent

Focused into, a pan-and-zoom editor is handed the whole ancestor frame, not
its card's footprint, so its chrome has room (the example's card list is a
220-point dock pane) while its content stays where the camera puts it. The
host keeps the last painting at the rectangle it was made for until the
editor paints at the new size, both on takeover and when handing the frame
back, rather than stretching it.

That only looks right if the editor paints just its content and chrome. A
frame is cleared to its `Root`'s `clear_color` (guides/adding_an_app.md,
Drawing the block itself), but while the editor is a placed child the
framework punches everything outside its placed rect through to the parent's
world (`PlacedHole` in `crates/be-sdk-beui/src/beui_frame.rs`). An opaque
background the editor paints around the whole view - fine in a tab - covers
that, and with it the entire canvas underneath. So fixed chrome gets its own
background where it needs one, and nothing solid wraps the pannable area. A
dock paints its panes' background only while its editor is not placed on a
parent's canvas (`provide_dock_shows_through` in
`crates/be-sdk-beui/src/beui_frame.rs`).
