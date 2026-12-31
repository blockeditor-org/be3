# Pan and zoom

An editor that pans and zooms draws a world at a position and scale. It has a camera
of its own (below): the example (`projects/be3/crates/be-app-example-pan-zoom`), Image, PDF,
Map and the games do. The infinite canvas still has the host's
(`capabilities.pan_and_zoom` in the manifest, projects/be3/guides/apps/editor.md, Pan and
zoom;
projects/be3/decisions/pan_and_zoom_camera_belongs_to_the_host.md), which
the sections from "What the editor is given" on are about; it moves to its own by
projects/be3/plans/simpler_subeditors.md.

## A camera of the editor's own

```rust
let camera = editor.camera(Camera::new(move || Some(page.get())));
view! {
    <PanZoom camera>
        <Canvas view={camera.view()}>..</Canvas>
    </PanZoom>
}
```

`Camera::new(fit)` keeps `fit`, a part of the world, fitted in what the bars over it leave
clear, until something moves it, and again from `camera.fit()`. `PanZoom` moves it by the
gestures below and reaches beneath the bars. The methods and what each means are in
`projects/be3/crates/beui-components-unstyled/src/pan_zoom.rs`; it is beui's, so nothing
of the host is in a pan: no message, no other app's frame.

- **`editor.camera(camera)`** has the frame's zoom actions and `ZoomBar` move it (Zoom
  controls), and keeps where the person moved it in the view block of the tab: so of a
  person on a device, and of that tab alone. The same block in two tabs, or on two devices, is
  looked at in each as it was there. One that follows its fit keeps nothing.
- **A camera looks at a point in the middle of its whole view**, bars and all, so a bar that
  comes, goes, folds or is carried moves nothing the person put where it is, while a fitted
  world follows it. The dock says what its bars cover (`provide_covers`).
- **A plain drag is the content's**: an `Interactive` within says what it takes, and pans
  with `camera.pan(by)` where the press was on nothing (the map, the PDF's page, a game's table).
- **A fit of another kind** ("the whole world" of a map that opens on a region) is
  `editor.fit_with(..)` after it.
- **A world wider than an `f32` tells points apart in** has `anchored(at)` say a point near
  where it looks, and lays its world out from `camera.anchor()` (the map's tiles). `fits_to`
  says how large it may be.
- **The world has a size of its own**, never the room's: what is kept of a view is a point of
  the world, which must be the same one in another window (Image's picture is as long on its
  longer side however many pixels it has). `full(scale)` says the scale that is 100% where that
  isn't a point for each of the world's (a picture's own pixels): the zoom is told
  (`zoomed()`), set and limited by it, and `scale()` stays the world's.
- **Something with keys of its own keeps the keyboard**: its `PanZoom` isn't `focusable`, and it
  hands `camera.key` the keys it has no use for (a game steps through its moves with Left and
  Right). `secondary_drags` leaves it a finger dragged beside a still one, which else zooms (a
  game's arrows).
- **The manifest declares nothing for it.** `capabilities.pan_and_zoom` is for the host's
  camera alone.

An app that isn't built on beui does its own camera in its own window: it hears the wheel, the
fingers and the keys as any input, draws what it shows, and keeps where it looks in its view
state. The host has nothing for it to ask.

## What the editor is given and asks for

`editor.canvas()` and `editor.scale()` are `Live`s the framework sets before
every frame (`beui::reactive::CanvasView`, a plain `{origin, scale}`). An editor
never told its view fills its space at a scale of one. It moves the camera by
asking: `editor.pan(delta)` and `editor.reveal(rect)`, to centre a rectangle of its
world, move it at once; `editor.zoom(factor)`, a step from where the camera looks or
goes to, `editor.zoom_to(scale)`, and `editor.fit` (below) are commands, which it
glides to (Gestures). The `room` of `editor.fit` and the points the pointer and drops
give are in the frame's points.

It names the node its content is in once, `editor.content(&node_ref)`; the
framework reports that node's rectangle as insets after every layout. That is
how the host knows what rectangle to pan and zoom and read gestures over, so a
wheel over the editor's sidebar is not a wheel over its content.

The canvas draws on beneath what floats over the editor (a phone's bar), while
the host fits, centres and reveals in what that leaves clear. So the content is a
frame laid out clear of it, and the canvas is in a `Bleed` (`beui::canvas`) in
that frame, which reaches out from it:

```rust
<Frame @node_ref={&content}>
    <Bleed>
        <Canvas @node_ref={&canvas} view={editor.canvas().signal()}>..</Canvas>
    </Bleed>
</Frame>
```

What is visible of the world is what `editor.canvas_rect()` shows of it, and
`editor.placed()` is the part that is clear.

It names its `Canvas` the same way, `editor.name_canvas(&node_ref)`, and
`editor.canvas()` is the camera in that canvas's own points (the host's view less the canvas's corner), which is what
the `Canvas` takes. After every layout of the app's document the framework finds
the canvas again through the node ref (`follow_laid_out` in
`projects/be3/crates/be-sdk-beui/src/editor.rs`, the document's `on_laid_out`) and, if it
moved, hands the new view at once, so the document lays it out again before it
paints or takes a press: a sidebar appearing beside the canvas, as on taking the
frame, leaves the world where the host's camera shows it. A point the pointer
gives is in the canvas's points once the canvas's corner is taken off it, and
`editor.canvas_rect()` is that corner's rect: it changes in the same layout as
`editor.canvas()`, so a conversion never mixes a new camera with an old corner.
Don't take off `editor.placed()` or `content_rect()`'s corner: those follow the content, which reports a frame
later, and don't fold a measured rect's corner into a view either. A layer drawn
over the canvas with no view of its own is in the canvas's points when it starts
at the canvas's corner; subtract `canvas_rect()`'s corner from rects in the
frame's points to draw them there.

## Fitting

What to fit is the editor's; keeping it fitted is the host's.
`editor.keep_fitted(|| Some(fit))`, called once, declares a `Fit`:
`Fit::World` (content laid out inside the world),
`Fit::Area(rect)` (a rectangle of the world: a PDF page), or `Fit::Centre`
(the world's centre at scale one: the infinite canvas's origin). It sends
`ViewChange::KeepFitted` only when that changes, and the host re-fits in the
same frame whenever the content band, the world or the chrome changes, with
nothing round-tripped through the editor (`FitArea::fit` in be-sdk-api, never
above scale one, shared by the root's camera and be-sdk-test's). It returns a
`Fitting` whose `fit()` fits it again, and makes that the frame's
`editor.zoom-fit`. `editor.fit(world, room, max_scale)`
(`projects/be3/crates/be-sdk/src/editor_state/fitting.rs`) is a one-off move instead; an
editor whose fit is its own hands it to `editor.fit_with(..)` (the canvas's fit
all).

The host's camera stops following the fit once moved by anything - a wheel, a
pinch, a pan-drag, or the editor's own `pan`, `zoom` and `fit` - until
`Fitting::fit()` sends `ViewChange::Fit`. `moved` is remembered per block while
the root runs (not in the view block), so a block reopens where the person left
it, or fitted if they never moved it. It follows only while the editor has a
frame and its chrome drawn; placed on a canvas, `fit()` is a single
`editor.fit` through the camera it is placed in.

## Zoom controls

The editor writes none. For an editor whose manifest declares `pan_and_zoom`
(`Toolkit::capabilities`), the be-sdk-beui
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
are that wheel and pinch on the web too (projects/be3/guides/beui/platforms.md, Input). Only the editor can tell that drag
from one on its own content, so the press goes to the editor, which calls
`editor.pan_drag()` when it pressed on nothing; the host then cancels the
pointer in the editor and pans until release, or until a second finger pinches with
it. A finger that lands on a rectangle the
editor reports as `drawing` while canvas touch is off does nothing until it lifts: it neither
reaches the editor nor pans or pinches (projects/be3/guides/canvas.md, device input).
So it is on a card there that only shows; one that takes input (the card being
edited, a checklist in place) hears its fingers, but where it reports `drawing`
itself (`CameraSpec::taking`).

**Two fingers that tap undo, three redo**, in every editor (be-sdk-beui's frame, `on_finger_tap`).
beui recognises the tap where it hears the fingers, by `Tapping`: they land, hardly move and lift
soon, with no pen down. Only what asked in the window tapped hears it, as an app runs once for all
its editors; a docked editor's tabs and bars are windows of their own (`DockedTabs::hear_taps`).
Over a camera's content the second finger is the camera's, so the root recognises it by the
same rule, puts the view back where it was and tells the editor (`Input::FingerTap`). On a child
that holds the frame it goes to that child, as Ctrl+Z does, and else to the editor whose
camera has the fingers: a press beside such a child takes the frame back first.

**A second finger pinches only while the first drags nothing.** The first's press is then
cancelled in the editor, which leaves everything as it was before the press (a canvas its
selection). Once the first has begun a drag it keeps it: every finger that lands meanwhile, anywhere in
the window, does nothing until it lifts, even once the drag ends. A drag has begun once a claim
takes the finger past the threshold, unless the claim is of a surface a finger draws on or
pinches (`FingerClaim::keeps_finger`; a canvas claims as a drawing surface but while a select
tool's gesture is under way); beui says so of its window (`window-requests.keeps-finger`), the
root notes it on the layer (`Layer::keeps_finger`), and the router gives the second finger to
no surface, so it holds for an editor, a card on it and a list that scrolls. Where no router is,
as in the demo, beui's core does the same. A
finger that carries something between surfaces leaves the others to themselves instead.

**Two fingers hold the zoom they began at**, so a pan stays at it however they
drift, and its zoom is found again after a pinch no one meant. Past a fixed spread
(`HOLD`) the zoom is what the fingers show, and back near where they began it is the
held zoom again. The pan is under the fingers throughout; the zoom leaves the hold and
comes back to it over a moment (`CATCH`). The spread is read once all fingers an input
moved are where it left them, and a finger that lands in place of one of the two holds
anew. Past the camera's limits the zoom waits for them to come back. A trackpad says itself whether it scrolls or pinches,
and holds nothing.

**A zoom command is glided to** (`GLIDE`): the zoom keys and buttons, 100% and fit. The
camera's target is where it goes at once (an editor says which point of its world goes
where, so a zoom past the limits still shows it: `ViewTarget`), and what it shows is on its way there, so a
second step goes on from the first, and a fit still followed as the window changes. A
finger that lands stops it where it is, a wheel's zoom goes on from there, and a pan
moves it on its way. Until the person does something an editor is still opening, and what
it asks for is there at once, as all is under reduced motion.

Both are `be_lib_motion::zoom` (`PinchHold`, `Glide`), which the root's camera steps
with its frames (`Embedding::step_cameras`) and beui's `PanZoom` with an animation.

A beui view with no host to hand it a camera (a standalone canvas, the demo's
stage) composes `beui::canvas::PanZoom`, which reads the same gestures into a
`Camera` its caller makes, fits and commands as above
([beui/components.md](beui/components.md), pan and zoom).

## Who owns the camera

The root keeps the camera of each pan-and-zoom editor it shows (be-sdk-root's
`camera`, projects/be3/decisions/a_roots_camera_is_the_host_camera_for_its_editors.md).
Whether a view has one depends on how the block is placed:

- **A frame of its own** (a tab, or the dock tab holding a joined editor's
  content): it keeps a camera, remembered per block while the root runs, so
  the block reopens where it was left. The camera hears the editor's moves
  (`change-view`, held until the camera shows) and takes the gestures over its
  content (the wheel, Ctrl and the wheel, a pinch, a middle drag or a drag
  with Space held), and keeps a fit the editor declares followed until
  something moves it. Each change tells the editor the part of its world it
  shows, at the camera's scale (`editor-shown.view-frame`,
  `Embedded::set_view`), so the app lays the view out against the content its
  frame shows. The gesture area is the content area less the frame report's
  `floating` rects, read where the window has the pointer whichever layer the
  router handed the input to, so a wheel over the editor's sidebar scrolls the
  sidebar and a gesture over a card is anchored on the canvas. It follows
  `capabilities.pan` (`stack.editor-of`'s `pan`), and on an editor's
  `pan-drag` it cancels the press the editor held (a touch's `cancel`, or
  `pointers-cancelled` for the mouse) and pans until its release.
- **Placed by a parent** (a card on a canvas, or a child that took the
  parent's frame): it keeps none. It is told the rectangle the parent placed
  it at and that rectangle's scale over its intrinsic size (`ViewFrame::placed`,
  `editor.in_place()`), so it centres its world on what it told the size of. The
  infinite canvas keeps that region as it is while it has its placer's frame
  (`CanvasState::region`), so neither its card nor its drawing moves while someone
  works in it. Every pan or
  zoom it asks for moves the nearest camera above it (`CameraSpec::placed`),
  never through the parent. That is why zooming while focused into a card
  moves the canvas under it (projects/be3/guides/apps/children.md, Under a root). A placed
  child without pan and zoom is scaled by the host instead: laid out at the
  assigned size and rendered at the rectangle's scale, with input mapped back.

A child that has taken the frame keeps the whole frame as its view, so a pan
changes what it draws, and it should change in the same frame as the canvas
under it. The parent's answer saying where the child sits arrives only after
the parent draws, so the root does not wait: beui marks each `Embed` inside a
panning `Canvas` (`Document::panned_by_canvas`), and the app reports those
children as `follows_view`. Each settle publishes where every camera looks
(`camera::looking`), and a child taking the frame that follows the view is
asked for its place mapped from the view its placer laid it out against to
that one (`PlaceAsk::shown_placement`), its view (its whole place, never
clipped, so its world stays put however little of it shows) and its frame's
content alike. The view reaches it through the root's host and the content in
its screen request, which can arrive a frame apart. The editor's canvas is
handed the view less its corner (above), so a world point shows where the
view puts it and the mapping holds.
A card needs none of that: a pan only moves its rectangle, so the host moves
its last texture.

## Drawing through it

An editor hands its `CanvasView` to `<Canvas view={...}>`
(`projects/be3/crates/beui-view/src/components/canvas.rs`, node in
`projects/be3/crates/beui-core/src/base/canvas.rs`, and `projects/be3/crates/beui-core-html/src/canvas.rs` on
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
repainting without relayout (projects/be3/guides/beui/text.md, Layout scale and raster). Hit testing goes through each space's scale
(`Rects::get`), so pointer events, `TextGeometry`, selection handles, the IME
area and anchored menus all work inside one, in its own units with `pos` in
the window's. Only an `Interactive` takes a press; an item that only draws is
transparent to the pointer, and `pointer=false` lets presses through even its
`Interactive`s (how the infinite canvas edits text only when asked). An
embedded `ChildBlock` sits in an ordinary item.

## The whole frame, and staying transparent

Focused into, a pan-and-zoom editor is handed the whole ancestor frame, not
its card's footprint, so its chrome has room while its content stays where the camera puts it. The
root keeps the last painting where it was made for until the editor painted at the
new size, both on takeover and when handing the frame back, rather than stretching it
(projects/be3/guides/apps/runtime.md, Late answers and idle editors).

That only looks right if the editor paints just its content and chrome. A
frame is cleared to its `Root`'s `clear_color` (projects/be3/guides/adding_an_app.md,
Drawing the block itself), but while the editor is a placed child the
framework punches everything outside its placed rect through to the parent's
world (`PlacedHole` in `projects/be3/crates/be-sdk-beui/src/beui_frame.rs`). An opaque
background the editor paints around the whole view - fine in a tab - covers
that, and with it the entire canvas underneath. So fixed chrome gets its own
background where it needs one, and nothing solid wraps the pannable area. A
dock paints its panes' background only while its editor is not placed on a
parent's canvas (`provide_dock_shows_through` in
`projects/be3/crates/be-sdk-beui/src/beui_frame.rs`).
