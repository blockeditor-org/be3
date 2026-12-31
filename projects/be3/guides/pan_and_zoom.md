# Pan and zoom

An editor that pans and zooms draws a world at a position and scale, through a camera of its
own: beui's `Camera`, moved by `PanZoom`. The example
(`projects/be3/crates/be-app-example-pan-zoom`), the infinite canvas, Image, PDF, Map and the
games do. The host has no part in it
(projects/be3/decisions/a_camera_belongs_to_the_app.md); what be-sdk-root still has of a camera
for its editors no app asks for, and goes by projects/be3/plans/simpler_subeditors.md.

## The camera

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
  where the press was on nothing (the map, the PDF's page, a game's table, the canvas) by handing
  the camera its press: `camera.grab(press)` as it lands, `camera.drag(press)` as it moves, which
  keeps the point grabbed under it, and `camera.throw(end)` as it ends, which has it run on from
  a finger. A press that lands while it runs only stops it: `grab` answers whether it did, and
  then it picks nothing there.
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
- **Something else moved the view**: `camera.show(area, margin, most)` glides to all of an area
  with room around it (the canvas's fit of its selection), `camera.reveal(area)` centres on
  it at once (what takes the keyboard, a person gone to).
- **A preview has no camera.** What a card shows of its block is the editor's choice, worked out
  from the room it has (the map's region, the canvas's).

An app that isn't built on beui does its own camera in its own window: it hears the wheel, the
fingers and the keys as any input, draws what it shows, and keeps where it looks in its view
state. The host has nothing for it to ask.

## Zoom controls

The editor writes none. Once it has a camera (`editor.camera(..)`), the be-sdk-beui frame registers
`editor.zoom-in`, `editor.zoom-out` (by `unstyled::ZOOM_STEP`, the `+` and `-` keys' step),
`editor.zoom-reset` and `editor.zoom-fit` (the camera's `fit()`, or what the editor hands to
`fit_with`: the canvas's fit of all it holds), so the palette lists them, and
`be_sdk_beui::ZoomBar` shows them on a dock bar: out, the zoom (which resets it), in, and fit.
`editor.zoom_actions()` hands them to a menu of the editor's own.

## Gestures

`PanZoom` takes the wheel, a trackpad's scroll and pinch, two fingers, and a drag with the middle
button or with Space held, over all it shows but what floats over that. The
outermost `Interactive` on the hit path whose finger claim pinches (`takes`,
`FingerClaim::pinching`) has them, so within one `PanZoom` nothing else pans. A trackpad's
two-finger scroll and pinch are that wheel and pinch on the web too
(projects/be3/guides/beui/platforms.md, Input). With canvas touch off, a finger that lands where one
draws does nothing until it lifts, a second one too (projects/be3/guides/canvas.md, Input).

**Two fingers that tap undo, three redo**, in every editor (be-sdk-beui's frame, `on_finger_tap`).
beui recognises the tap where it hears the fingers, by `Tapping`: they land, hardly move and lift
soon, with no pen down. Only what asked in the window tapped hears it, as an app runs once for all
its editors; a docked editor's tabs and bars are windows of their own (`DockedTabs::hear_taps`).
`PanZoom` then puts the view back where it was as the first landed.

**A second finger pinches only while the first drags nothing.** The first's press is then
cancelled in the editor, which leaves everything as it was before the press (a canvas its
selection). Once the first has begun a drag it keeps it: every finger that lands meanwhile, anywhere in
the window, does nothing until it lifts, even once the drag ends. A drag has begun once a claim
takes the finger past the threshold, unless the claim is of a surface a finger draws on or
pinches (`FingerClaim::keeps_finger`; a canvas claims as a drawing surface but while a gesture that
selects, moves or resizes is under way); beui says so of its window (`window-requests.keeps-finger`), the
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

**A zoom command is glided to** (`GLIDE`): the zoom keys and buttons, 100%, fit and `show`. The
camera's target is where it goes at once, and what it shows is on its way there, so a second step
goes on from the first, and a fit still followed as the window changes. A finger that lands stops
it where it is, a wheel's zoom goes on from there, and a pan moves it on its way. All is there at
once under reduced motion. What was thrown (`throw`) runs on as a list does, until a finger lands
or anything else moves it.

Both are `be_lib_motion::zoom` (`PinchHold`, `Glide`).

## Drawing through it

A `CanvasView` (a plain `{origin, scale}`) goes to `<Canvas view={...}>`
(`projects/be3/crates/beui-view/src/components/canvas.rs`, node in
`projects/be3/crates/beui-core/src/base/canvas.rs`, and `projects/be3/crates/beui-core-html/src/canvas.rs` on
the HTML core). Each `CanvasItem` carries a rectangle in world coordinates mapped
through the view (`origin + point * scale`), and the view's origin is in the
canvas's own points on both cores: the items move with the canvas as any node's
children do, so a scroll or a sidebar carries the world along and asks nothing of
the canvas. One under `PanZoom` takes the camera's `view()`; one with a view of its
own (Settings' display arrangement, fitted to its displays inside a scrolled page; the
video timeline's scroll) builds it from its own size and offsets alone. Never fold a
measured rect's `min` into a view: that follows the layout a frame late, and inside a scroll the measure and the view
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
