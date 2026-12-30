# The app framework

How be-sdk and be-sdk-beui turn the app protocol into an editor's views, for
work on the framework rather than on one app. The protocol itself is described
in `projects/be3/crates/be-sdk-api/PROTOCOL.md`.

## The crates

- `projects/be3/crates/be-sdk`: the core, with no UI framework in it. It speaks the app
  protocol, keeps what each `Editor` names, gives every screen the host
  asks for and every window an instance opens a surface of its own, and owns
  the wgpu device. Its state (content, graph, editor, artifact and creation
  state) is plain values with change callbacks
  (projects/be3/guides/blocks/apps.md, State and change callbacks), so any UI
  framework can adapt it.
- `projects/be3/crates/be-sdk-beui`: what every beui editor goes through. `BeuiApp<A>`
  implements be-sdk's `App` for a `BeuiRoot`; its traits on the `Editor` turn the callbacks into
  signals, and adds the frame's chrome, menu and children.
- `projects/be3/crates/be-sdk-beui-platform`: beui's platform for an app module (fonts,
  renderer, the runner).
- `projects/be3/crates/be-sdk-beui-platform-api`: what the two share. be-sdk-beui reaches
  the platform only through the symbol `__be3_beui_app_runtime`, so editing
  the platform rebuilds no editor library. Whatever runs an editor links it
  (`extern crate be_sdk_beui_platform as _;` in the beui library and
  be-sdk-test).

A framework other than beui implements `be_sdk::driver::Regions` over its
runner and returns a `Driver` from `App::views`, which keeps surfaces, damage
and asks for it. An editor with no framework at all implements `App` and
`ViewHandler` against be-sdk and uses `be_sdk::app!`;
`projects/be3/crates/be-app-example-triangle` is the example and its tests drive the
handler directly.

## Views

The host shows an instance in one or more views (`be_sdk_api::View`: a
`ViewId` unique in the instance, and a `ViewPlacement` naming who places it):
its main view, a preview or artifact settings, a dock tab body, bar or dialog,
a further display of a desktop host, a window it opened, or an anchored view.
Only `ViewId::MAIN`, `PREVIEW` and `ARTIFACT_SETTINGS` have fixed meanings;
otherwise the placement says what a view is.

All instances of one module share a `be_sdk::Module` and one `ViewHandler`,
which `App::views` makes as the first view is shown. The core sends every view's
calls to it as `ShownView`s: input, `frame(&[ShownView])` (one call frames
every shown view, so a view just asked for is drawn in that call), and
`paint` into a `PaintTarget`. A surface's age says how many presents ago it
was last painted; at age 0 the core cleared it and the handler paints
everything, otherwise only what changed. The texture may be larger than the
canvas (`PaintTarget::texture`): the handler lays out and paints the canvas
(`width`, `height`) at its top left. `paint` returns the rectangles it changed (`None` if
it painted nothing at all, and the view then shows nothing),
which the core reports as the frame's damage and passes to be3:gpu's
`present` as what changed, so a host redraws only those of where it shows
the surface (be-host's root window, `root::window::changed_area`).

A `Frame` carries what changed, when to draw again, the reports the host is
told, `asks` about windows, and `WindowRequests` (cursor, pointer lock, IME
area, back, keyboard, intercepted keys, paste kinds, every-sample), which the
core reports only when they change.

## beui's side

`AppRuntime::launch` starts beui's runner for the module's one beui `App` and
registers a `Driver` over it as the module's handler (projects/be3/guides/blocks/apps.md,
The region driver), then returns; the host's
calls drive frames. The framework runs one beui `Context` and one `Document`
for the whole module, opens a beui `Window` per view at the view's size (so
it lays out at that size in the frame that shows it), and builds
`<A::View editor />` into the frame window once. Each window is painted by
beui's wgpu renderer straight into its view's surface, all sharing one set of
pipelines, atlases and images. When the app's layout stops listing a screen,
both sides drop that view's surface and textures at once, so an app showing
nothing holds no per-view GPU memory.

Input goes to its view's window: the window of the view it came through,
which is the one a press began in, or once that has gone the window of the
view the host says it is `over`. A press in an anchored view that has closed
goes on where that view showed. Pointer input with none of them is dropped,
never sent to another view; keys, text and modifiers, which every window
shares, go in all the same. Input for a view the host announced after
the module's last frame waits until the frame opens its window, and so does
everything heard after it, so the runner hears input in the order it came: a
pointer resting where a view appears hovers that view.

The app surface is not an sRGB format, so beui encodes gamma there and linear
where it draws its own window.

`Views` (`setup.get::<Views>()`) gives the platform each view's size, scale,
placement and `FrameSpec`, and takes its `Report`: content, painted and
floating rectangles and press claims. What an anchored view dims (an app's sheet
or dialog) it doesn't paint: its report says the rectangle and colour
(`frame-report.scrim`), and the root lists a layer that is only that fill right under the view's, so
it dims what other apps and the host show there too: out to the display's edges for a sheet, else
within what shows of the view it is opened in. A colour that changes, as a sheet moves, is put
in the layers as they are drawn and settles nothing. What lies under two such fills is as dark
as under the darker (`fill_scrims`), so a sheet taking another's place darkens nothing for the frame
both show. Under the rects its
overlays paint (`floating_painted`, less the marks) the platform erases the
view's clear color before painting (`surface.rs`, `erased_under`): the host
draws those parts above the view's children and the windows it opens, and backs
the view with its clear color itself, so a toast or the desktop's volume level
brings only its own rounded card over a program window, and fades to nothing.

What a view lies on (PROTOCOL.md, `screen-request.effects`) goes through the core as names and bytes: a
`ShownView` says which effects its host offers under it and what it anchors, and its `Frame` answers with the `EffectSlab`s it left room
for, in its points. The core scales them to the painting's pixels and sends them with the present, so a frame whose slabs changed
says it `changed`. A handler of any framework fills them with be-lib-glass-look alone (its `NAME` and a `GlassLook`'s
`params`) and needs nothing of beui. For beui the platform tells each window its effect (`Windows::set_hosted_effect`)
and each layer space that of the layers that leave it (`LayerSpace::effect`), and `Report::effects` and `EscapedLayer::slabs` bring back
`Document::effect_slabs`.

A view knows nothing of monitors; an app that lays out per monitor (the
desktop's bars) reads `DisplaysWatch`. A panic anywhere in the app stops the
whole module.

## Windows

The platform shows no main window. It opens only the windows it placed,
unless a view says the host shows windows opened from it as its own
(`ShownView::windows`, set for the desktop shell). Then the module hosts every
window: a dock window or a window opened `AtPointer` is asked of the host
with an `Open` naming the view it came from, along with its moves, raises,
resizes and closes, in document order on the instance's first view's frame.

A window is drawn in the frame that opens it: the core gives it a screen
numbered by the app (`ScreenId::opened`), frames it with
`ViewHandler::frame_opened` from the same beui frame, and sends it in the
layout before the commit that opens it; the root adopts the screen so the window shows in the frame that applies the
commit. Any other window is an overlay inside its view.

## Anchored views

A view may anchor views of its own, which the host draws above every view
(PROTOCOL.md, Anchored views): menus, popovers, tooltips, small dialogs and
edge sheets that escape the editor's frame. The core does the protocol's part
for any framework (`screens.rs`, `Screens::frame`): it gives each anchored
view a screen of its own, frames it with `frame_opened`, and reports, paints,
lays out and presents it in the same commits as its parent. It drops anchored
views whose parent reports no frame or anchors none.

In beui an overlay that escapes its window is a layer, and a window's layer
space is its view's anchor space (projects/be3/guides/beui/overlays.md, Layers that escape
their window). `projects/be3/crates/be-sdk-beui-platform/src/escaped.rs` turns each
escaped layer into one anchored view; input on it goes to beui as
`Incoming::layer`, and a press outside dismisses it through
`ViewHandler::dismiss_anchored`, which becomes `Context::windows().dismiss_layer`. A
child placed inside an escaped layer is placed in that layer's anchored view.
The root draws anchored views from the commit with no round trip, each a
layer over what it places (be-sdk-root's `Embedded::anchored`,
`Children::anchored_layers`), and hit-tests them first.

## Input

Pointer input arrives as `TimedInputs`, each sample stamped with when it
happened on the app's frame clock (`be_sdk::instant_at`). The host sends one
`InputBatch` per screen at a time and merges the next into one still queued,
so input never backs up. By default it keeps only the latest move of each
pointer between other events; a drawing tool sets `every_sample` (beui's
`every_sample` on an `Interactive`) to get every sample. A press held over
another of the module's views stays in the points of the view it was made in,
and says beside them which view it is `over` and where in that one's
(`InputOver`). The host works both out from where it shows the views as it
aims the input, so a bar that moves in the frame that takes it in moves no
finger. What was pressed goes by the first, so a finger that scrolls a page
goes on scrolling it as it crosses the app's own bar; carries and what the
pointer is over go by the second. A platform that gives a pointer's place in
the window it is over alone has it related to the pressed one by
`Windows::point`. Where nothing says how the two lie, the press stays where
it was but counts as having moved (`PointerInput::strayed`): it clicks and
holds nothing, and a drag lifts. A finger that no scroll or drag had taken by
then is cancelled.

## Fonts

An app opens no font file: the host sends its fonts (the `fonts` watch) as soon as
the app connects, and be-sdk-beui-platform keeps one `FontLibrary` for every
context of the app (`be_sdk_beui::context()` for painting outside the views,
as the canvas's export does). A character no font covers is reported back and
a native host answers with a system font (fontconfig on Linux); the web host
has none to offer. Tests use only beui's bundled fonts
(`AppRuntime::use_bundled_fonts`), so paintings match on every machine.

## Where the pixels live

An app never learns where its pixels live. It is handed an opaque texture:
natively a texture in be-host's own device (nothing exported or
imported), which the host composites where the root's layer list shows it
(projects/be3/guides/apps/runtime.md, The layer list), in the browser one on the app worker's device, drawn into a canvas
the page places and stacks in `#layers` as the root's layer list says.
Its wgpu calls reach the device over the `be3:gpu` world
(projects/be3/guides/app_libraries.md, The gpu).
