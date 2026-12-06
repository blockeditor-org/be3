# The host as a platform adapter

Depends on: none.

be-host shrinks to what is the platform: windows and input, the GPU, the wasm engine and OS
services. Everything with a UI moves into wasm guests: a root guest the host calls synchronously,
which is the app, and below it the shell and apps as today. The root guest runs the block stack
as an instance of its own, and the host knows nothing of it.

Why:

- An app written once behaves the same everywhere only if the host does. With the compositor and
  shell in wasm, the host's own UI is identical on every platform.
- beui is compiled twice today: natively into be-host, and to wasm in the beui app library
  (guides/app_libraries.md), which already runs on every platform. Afterwards only the wasm copy
  is left.
- A small native host is less code to port and check per platform.

In November 2026, be-host's native Linux dependency tree was 674 crates, 83 of them first-party,
including all of beui, the block stack with SQLite and rustls, symphonia and
be-server (`be-host-stack/src/embedded_server.rs`).

This plan adds no security boundary. Every guest is trusted, as every app is today, and the host
keeps only the per-app rules it already enforces (guides/apps/host_services.md), such as a
revision history editor being unable to change a block.

## The shape

```
host (native, per platform)
 └─ root guest: the compositor, or Space while it is on, driving the compositor    synchronous
     ├─ the block stack: its own instance and thread, spawned by the root guest
     │   └─ type modules: an instance each, spawned by the block stack
     └─ the shell (workspace-ui, or the desktop app under --desktop) and apps     asynchronous
```

The compositor is a fixed root. workspace-ui stays the shell, as an editor the compositor runs,
rather than becoming the root itself.

## What the host keeps

- The platform adapters: winit, DRM, Android and the web page, with window state, input
  normalization, clipboard and IME. They use the types the beui platforms already use
  (`WindowRequests`, `WindowReports`, the input vocabulary), but no widgets, text or fonts.
- A wgpu device every guest draws on, as apps do today, the GPU proxy (`be-wasm-gpu-host`) and
  the pass that composites the layer list (below).
- Routing input between surfaces (Input, below).
- The wasm engine, the linker (`be-wasm-link`) and the sandbox service (below).
- Capabilities guests are granted:
  - files in the data directory, and the lock that keeps a second be-host off it
  - WebSocket and HTTP
  - timers and the frame clock
  - randomness
  - opening URLs
  - push tokens and notifications
  - sound output as PCM
  - password checks (PAM in the login session)
  - read-only statistics (process memory, step times) for the debug panels
- The AccessKit platform adapters, fed the one tree the root guest publishes.
- OS desktop integration: be-host-wayland, be-host-services and be-host-win32*.
- OpenXR: the runtime, session, frame loop, poses, swapchains and composition layers
  (beui-layer-xr without its beui `Layer` wrapper).

The host has no text and no fallback UI of its own. A window opens at once, so the user sees
something happening, and shows a plain background colour until the root guest commits its first
frame. Where be-host already owns what the screen shows before then, it keeps that instead:

- **Android:** the splash screen Android shows at launch stays until the first frame, held with
  `setKeepOnScreenCondition`, which `MainActivity` does not call yet.
- **The login session (DRM):** the display keeps what it showed, such as the display manager's
  last image, until the first frame.
- **Web:** the page may show DOM text while the root guest loads.

A failure before the first frame is logged and the window stays blank: the host has no way to
render text, so it shows no error of its own.

## The root guest

The root guest is the app. If it traps, be-host exits as it would on a panic today, so this is no
worse than now. Apps below the root are restarted by the compositor as the host restarts them
today.

The host calls it inline on its frame thread rather than stepping it on a worker:

```
(XR)  xrWaitFrame, xrBeginFrame, locate the head and controllers
      guest.input(events)
      guest.frame(predicted display time, poses)
        lays out and asks its children for frames; returns Pending while it waits for them
      the host waits on the children's answers, up to the frame's deadline, then calls again
      guest.frame(...)
        paints and submits its GPU work; returns the layer list and an accessibility update
(XR)  xrEndFrame
```

**Settling children.** Today the host waits for every app's answer before painting, up to the
frame's deadline (guides/apps/runtime.md, Settling), so a child the parent resized or moved is
drawn in its new place in the same frame. The root guest keeps that, without blocking its main
thread: its frame export is resumable. Inside, the compositor writes ordinary async Rust that
awaits its children's commits; the export returns `Pending` naming what it waits for, and the
host, which owns the children's channels, calls it again when they answer or the deadline
passes. The engine needs no async support of its own, so this works on V8 natively and on the web's
main thread alike. If that proves awkward, the fallback is two exports, `layout` and `present`,
with the host waiting between them.

Built natively (step 4a): the entry is `be3:root` (`crates/be-wasm-root-api`). The root exports
`frames.frame`, an async op the host starts and steps the root through until it answers, and
imports `host.deadline`, which answers once the frame's deadline passes, so the root races its
children against it. A step that leaves `frame` unanswered is `Pending`, and what it waits for is
the ops it left open. `crates/be-wasm-root-host`'s `Root` runs the root on the calling thread
(`be_wasm_host::App`, stepped inline), serves it the sandbox and `deadline`, and between steps
waits on a bell its instances, compiles and own wakes ring, up to the deadline, then up to
`STEP_TIMEOUT` past it for the root itself. `frame-done` carries the layer list in be-lib-layers'
encoding (`LayerList::encode`). `crates/be-wasm-root-testing` is the root its tests run, which
settles one echo child.

Natively, a host frame may step the root more than once (be-host's `RootShell::frame`): what
be-host serves after the root's frame (an answer to an app's call, frames relayed to an app)
would otherwise wait for the next frame to reach the app, a frame per call and answer. So while
serving sent the root something (`Root::host_sent` grew past what its frame left, such as the
completion of a deadline it dropped once its apps answered), be-host steps it again in the
same host frame, with a deadline already passed so no app is waited on, up to `ROOT_PASSES`
(3) and while another pass as long as the longest so far ends before the frame's deadline, and
shows the last pass's layer list and input method area. Typing steps it about 1.4 times a
frame; an idle frame once (`an_idle_text_steps_the_root_once_a_frame`). A keystroke
into a text that retitles it went from 6–7 frames to 3–5 (be-host-tests'
`a_keystroke_into_a_text_settles_in_five_frames_or_fewer`). The page's root does not yet: its
`Root::frame` answers once, asynchronously; doing the same there means stepping it again from
the answer's callback while the page's frame has time left.

Built on the web (step 4d): the same crate's `web` half instantiates the root on the page from a
module compiled with `WebAssembly.compile`, and steps it inline with the stepping natively shares
(`Core`). `Root::frame`, called from `requestAnimationFrame`, steps the root as far as it goes, for
4 ms of the page's thread at most, and returns; the root's `Pending` is a microtask the page queues
whenever an instance's worker answers, a compile finishes or the root wakes itself, and a timer at
the deadline and at the patience past it, and a root with more to do past its 4 ms resumes as a
task of its own, after the page's input and rendering. The drawn frame is handed to a callback. `crates/be-wasm-root-web-testing` runs 4a's root
so in Chromium. be-host runs one in place of its own UI with `--root=APP` (Steps, 4e5c).

Built (step 4e5a): the root's `input` export, `input.deliver(window, events)`, the window's input
since the last call as be-lib-ui-types' `input::encode` (be-wasm crates may use only be-wasm
ones, so it is bytes, as the layer list is). `Root::input`, natively and on the page, starts it,
and the root takes it in with the frame being drawn, or else the next one, so it routes by the
layers it drew last, and answers once it has routed. be-wasm-root-testing's root routes it with a `Router` per
window over that list (be-sdk-root's `Windows`, since 4e5b), and sends its child what lands on its
screen, in the child's coordinates.

Built (step 4e5b): `crates/be-sdk-root`, what a root links to embed apps (Steps, 4e5b).

Its rules:

- It is be-host's own module, staged with it, never one from user bytes.
- It never blocks its main thread: no waiting on atomics or on locks another thread may hold.
  These are the browser main thread's rules, which beui already follows.
- Its own calls have no deadline; only waiting for children does (`FrameClock::deadline`). A slow
  root frame is a slow frame, as a slow host frame is today.
- While Space is on, Space is the root and drives the compositor within the same host frame and
  on the same thread (Space and headsets, below).
- On the web it runs on the page's main thread, called from `requestAnimationFrame` or the XR
  session's frame callback: WebXR runs only there, and a page cannot call into a worker
  synchronously. The page becomes thin JS plus this guest.

What moves into the compositor:

- `crates/be-host/src/compositor`: app views, anchored views, desktop windows, editors, the camera
  and the palette.
- `crates/be-host/src/ui`: the lock screen, onboarding, saving, keep changes, organization,
  dialogs, toasts and the debug panels.
- be-root-accounts-ui.
- be-host-runtime's orchestration, as a guest library: pacing, settle, restarts and grafting the
  accessibility trees. Routing between surfaces stays in the host (Input, below).
- beui's inspector, and drive's commands. drive's socket (`beui-layer-drive/src/socket.rs`, a
  `UnixListener` served from std threads) cannot run in a guest, so it stays in the host. The
  host answers the clock controls (`clock`, `hurry`, `pause`, the pinned wall clock), since it
  owns the frame clock, and the platform's commands (`shot`, the dialogs drive stands in for).
  It passes the rest to the root guest as messages: `tree` and `find` (its accessibility tree),
  `paint` (the painting it assembles), `settle`, `synced` and `offline`. Presses by name come
  back as a point, which the host delivers as input (Input, below).

## The layer list

Each frame the root guest returns, for each OS window, its layers in z-order. Each layer has a
surface handle, a 2D affine transform, a clip (a rectangle or rounded rectangle), an opacity and
whether it is shown. The surfaces are:

- the root guest's own, of which it may have several, such as one below its children and one
  above;
- each instance's screens and anchored overlays;
- surfaces the host owns, such as program windows;
- later, web documents (iframes).

- **Native:** a wgpu pass in the host draws the layers. OS compositor planes may take it over
  later.
- **Web:** the page applies the list as CSS to the canvases it already places
  (`be-host-runtime/src/web/canvases.rs` and `overlay.rs`). A child's `OffscreenCanvas` goes to
  its worker when it is spawned, and the root guest names it only by handle.
- **Only the host composites app surfaces.** No guest reads another instance's pixels: on the
  web it could not, since each app worker has its own GPU device. A guest gets back only windows
  the host composited for it (Space and headsets). Nothing in the host blurs; an app that wants a
  blurred backdrop draws one from its own content.
- **Damage:** each surface reports damage rectangles and layers keep stable ids. The host
  transforms each surface's damage and adds the old and new bounds of every layer that moved,
  appeared or went, or whose opacity, clip or visibility changed, for e-paper's
  `FB_DAMAGE_CLIPS`.
- **OS windows:** the root guest opens, sizes and closes them (one per display, dock tabs floated
  out, popups that escape their window) with `WindowRequests`, and the host answers with
  `WindowReports`.
- **Offscreen windows:** the root guest may also open a window the host composites into a texture
  or a headset swapchain image instead of onto a screen. Only Space uses them.

Built (step 3): the list is `be-lib-layers` (`LayerList`, `WindowLayers`, `Layer`), naming
surfaces by handle (`Surface::Root`, `Screen`, `Anchored`, `Host`), with the transform from a
surface's pixels to the window's points, the clip in the surface's pixels, the rounding of the
surface's own corners, and `WindowLayers::damage`. It serializes (`LayerList::encode`), as the
root's frame carries it (step 4a). The host's own UI is its only producer
(`be-host-runtime/src/layers.rs`); the web builds the frame's list (screens under
`Surface::Root(0)`, anchored views and what lies over them above it) and applies it as CSS to
its canvases.

Built (step 4b): natively each window is drawn from its list in a pass of its own
(`beui_draw::compose`, beui-renderer-wgpu's `composite.rs`; guides/apps/runtime.md, The layer
list). The window's renderer paints the host's UI into textures, `Surface::Root(0)` and one above
each anchored view it shows (`Root(1)` above the first), for what is painted after that view. Drawings list the
surfaces they show (`Draw::layers`), program windows as `Surface::Host` (Wayland's `WindowDraw`,
win32's `TextureDraw::hosted`), one list per renderer, so per OS window and per display, with no
`window` set yet. Screens and program windows are still drawn in place in the UI's paint order,
so nothing changes visibly: they blend over the UI beneath them and inside its groups and
filters. The pass composites only the roots and the anchored views between them, in paint order, and draws
again only where `WindowLayers::damage` says, which is the e-paper display's damage.
`texture_quad` takes a radius per corner, and restacking damages only where two layers that
swapped order overlap. Cost: a texture the window's size, and one more for each anchored view
that shows, and a pass over the damaged area drawing one quad per root and anchored view; a
frame also walks the displays that hold drawings and their ancestors (on the CPU), and prepares
the drawings that were damaged or moved. Keeping the list across frames and patching it from the
tree's changes would remove the walk.
Known limit: an anchored view nested in a group or filter only avoids the worst case. The roots
split after the group, so the view ignores the group's opacity and filter, and what the group
paints after it lands below it; the renderer says so once on stderr. The compositor in the root
(4g) should place anchored views outside groups, or the list grow a group of its own.
Compositing a screen apart from the UI, rather than in place, waits for the root guest (4g),
which decides what lies under its screens (a hole, as on the web, or a root split around them).

## Input

The host routes every event to the surface it is for, from areas the root guest declares, as
beui routes inside a document today (decisions/beui_hit_areas_are_declared.md;
guides/beui_keyboard.md, One input path). It is one way for every surface, and the web forces it:
a parent can neither intercept nor deliver again an event inside a cross-origin iframe, so a
future iframe web app gets the real events the user started, which the browser grants rights from
(fullscreen, the clipboard, playing sound), rather than copies relayed through `postMessage`.

Each layer declares, beside its placement:

- its hit area: the whole surface, a region, or nowhere;
- its gesture area: where its placer's camera takes wheel, pinch and pan-drag first;
- whether it captures presses, as a scrim or a popup does, for the compositor to dismiss;
- whether a press focuses it (popups and the on-screen keyboard never take the focus);
- its placer, so a gesture reaches the right camera.

The host applies the rules beui applies to its forwarding catchers today:

- **Pointer:** one hit test against the last committed layer list, so a surface that moved this
  frame is hit where it was, as in a browser. Gesture claims go outermost first, as the camera's
  do now (guides/pan_and_zoom.md, Gestures): a pinch with one finger on a canvas and one on an
  editor placed on it zooms the canvas. A press captures the pointer for its surface until every
  button lifts. Hover and the cursor shape follow the surface under the pointer.
- **Touch:** a finger that lands for a gesture an outer claim takes, such as a pinch begun on an
  app, cancels the earlier fingers in the app and gives them all to the claimant.
- **Keys** go to the focused surface, except the chords the compositor declares
  (`Router::intercept`), which go to it first. Since the root takes every raw input before beui
  sees it, the compositor gives its own router its chords, and be-host keeps no list of them:
  `be3:root` carries none. A press focuses the surface it
  lands on unless its layer says otherwise, and the compositor can move the focus (Tab leaving an
  app's last field, the palette closing).
- **IME:** the focused surface reports its field's area, which the host transforms by its layer.
- **Pointer lock** is granted only to the focused surface, and released when it loses the focus.
- **Accessibility actions** reach a surface by node id.
- **drive** presses at the window, so its input takes the same path.
- **Handing over a press:** the surface holding one may hand it to its placer (`pan_drag()`). The
  host cancels it in that surface and sends the rest to the compositor.
- **Drag and drop** between surfaces is a session the host owns: the source starts it with its
  payload, and the host sends drag-over events to the surface under the pointer and the drop to
  the one under the release.

The **forwarding router** is these rules, given a hit test, as a crate below beui. The host hands
it a 2D test over the layer list, and Space a ray test (Space and headsets). An app that places
children and wants to route to them itself can use it too. beui-core's routing inside a document
stays its own.

Built (step 3): the router is `be-lib-input-router` (`Router`, over a `HitTest`), and
`WindowLayers` is its 2D test (each layer's `LayerInput`: hit and gesture areas, `captures`,
`focuses`, `placer`). It routes pointer capture and hover, gestures outermost first, a finger
landing for an outer claim, keys with the compositor's chords, focus on press, the pointer lock,
handing over a press and drag and drop.

Built (step 4c): the router is the only place these rules live. beui-core's forwarding catchers
route through it (`interact::forward`): each pointer event asks it who holds the pointer
(`Router::press`, `moved`, `release`, `cancel`, one hold per pointer and button), a wheel or
touchpad gesture who takes it (`gesture`, a held one latched to the catcher it began on), and
the end of the frame who heard the pointer leave and the focus move (`entered`, `hover`,
`focus`). Its hit test (`forward::Catchers`) is beui's own: the catcher beui's hit test finds
under the point, after its overlays, scrims, claims and the camera's gesture areas, and whether
a middle press pans (`HitTest::pans`). `Router::route` builds the same steps into routing a
window's raw `Input`, for the host once it routes between surfaces. Where the router's rules and
the catchers' differed, the catchers' were kept, since every host test relies on them: a
mouse's or pen's press holds its catcher for its other buttons, and each finger is its own
pointer. The one change is latching: a held scroll or touchpad gesture now stays with the catcher
it began on. (A key's release went to the focus then; since 4g4's review it goes where its press
went, the compositor for a chord it took, as beui holds a key for what took its press, so the
release of an Escape that closed a root's dialog never reaches the surface the focus went back
to. Only `Router::route`, the root's routing, routes keys.) The IME area, accessibility actions by node id and drive's presses already take
this path, since they reach catchers through beui's document.

Built (step 4f1): beui hands a program the platform's raw input (`Program::input`), and
be-host's `--root` hands all of it to the root, which routes it with `Router`; the root names
the IME area of its focused surface (`frame-done`'s `ime`).

Built (step 4g1): what the root asks of the window and what its input carries. `frame-done`
asks for every sample of the pointer's moves, a cursor shape (by its CSS name) and the pointer
lock, which be-sdk-root answers from what its apps' screens ask (`Embedding::requests`: the
cursor of the screen under the pointer, the lock while the focused screen holds it, every
sample while a screen shown wants them) and be-host sets as beui's window requests; each input
`input.deliver` carries has the frame clock's time it was sampled at, when the platform said
(`Program::input` gained it), which an embedded app hears as its input's time.

What is left, with the compositor in the root (4g): the host's UI routes through the root's
`Router` as each area of it moves in, each declaring its layers' `LayerInput` (an app view's
hit and gesture areas and placer, a scrim's `captures`, a popup's `focuses: false`) and the
chords it takes along the focus (its actions, the palette, Tab and F6 between surfaces) as the
router's intercepted chords. The host's own beui UI is never routed through `Router` while it
still lives in be-host (4f2 merged into 4g).

After a resize, input is routed against the list drawn at the old size until the next frame
draws, though a press already held still reaches its holder.

On the web, a focused cross-origin iframe keeps its keys, so the compositor's chords reach it only
once the user presses outside it, as in a browser. An iframe placed in a pan-and-zoom editor sits
under a shield the host lays over it: gestures and taps on it go to the canvas until a tap
activates it, which lifts the shield, and a press outside puts the shield back. An iframe that
posts its gestures back to the host could feel closer to native, but that is not planned.

## The sandbox API

A new WIT interface the host serves to the root guest, and to apps for their workers
(guides/adding_an_app.md, Workers):

- `compile(bytes) -> module`, hashed and cached. It completes later: natively the host compiles
  on a thread of its own, and on the web with `WebAssembly.compile`, or in the spawned worker
  for a module only that worker runs, never with a synchronous `new WebAssembly.Module` on the
  page's thread. On the web the `module` it returns is the `WebAssembly.Module`, which the page
  posts to each worker it spawns.
- `spawn(module, config, imports) -> instance and channel`. The config sets the memory limit,
  threads and libraries.
- There are two ways to spawn:
  - **A staged app**, by app id. The host loads it with its manifest and binds the imports it
    serves to that app, as it does today.
  - **A module from bytes.** It gets only the imports its spawner serves.
- The channel speaks the existing app protocol (`be_wasm_guest_host::Channel`), with the spawner
  as the other end.
- On the web, spawning makes a Web Worker from the page.
- Guests run on V8 natively and in the browser, neither of which offers fuel or canonical NaNs
  (decisions/guests_run_on_v8.md), so a guest that must be deterministic stays on wasmi; a hung guest is
  stopped by terminating its isolate.
- It is one async interface for every caller, its calls async ops like every other guest call
  (decisions/guest_calls_are_async_ops_except_local_ones.md). The root guest awaits them from its
  resumable frame, which returns `Pending` until they complete. The root's frame entry is an
  export the host calls, not a guest call, so that decision does not cover it.

Built natively (steps 1 and 2): the WIT is `be3:sandbox` (`crates/be-wasm-sandbox-api`), where
`spawn` is the `instance` resource's constructor, taking a source, `module(module-id)` or
`app({app, module})`, and the channel its `send` and `next`; `be_wasm_host::sandbox` does the work
and `crates/be-wasm-sandbox-host` serves it to a guest (guides/apps/runtime.md, Backends). A
compile turns the memory a module defines into an import, so one compile serves instances given
different memory limits. A staged app's module, its entry point or one of its workers, is found by
a loader the host gives the `Server` (be-host-runtime's `staged_app`), and runs with its libraries
and WASI but no display. Every app is served one already, for its workers, which spawns only its
own app's modules and, since 5d4, modules it compiled (guides/adding_an_app.md, Workers).
`crates/be-wasm-root-host` serves the root one that may spawn any staged app (step 4a). On the web
the same `Server` spawns an app's workers, each in a web worker of its own, and compiles a module from bytes on the page with
`WebAssembly.compile`, once per page for the same bytes, with its memory imported as natively,
refusing one that imports more than its transport; each instance of it is a plain worker the page
posts the `WebAssembly.Module` to, with a memory capped at the instance's limit (step 4d). The
browser cannot cap a staged app's worker's memory.

An app's platform calls (clipboard, drag and drop, file dialogs, opening URLs) are served by the
host directly for that app, and the compositor can turn them off for it.

Other users:

- The block stack spawns type modules itself: the root guest grants it the sandbox API for
  modules from bytes. Each type module is an instance of its own, natively on a thread of its own
  and on the web in a worker, as be-block-type-host's V8 and web worker sources run them
  today (guides/type_modules.md).
- The Games app keeps running game modules on wasmi inside its own module (tabletop-host), since
  neither V8 nor the web has canonical NaNs.
- The input remapper (`be-host-remap-host`) runs through it (step 1).

## The GPU

- **Devices:** natively every guest draws on the host's device, as every app does today
  (guides/apps/framework.md), so an instance's presented texture is already on it and never
  leaves the GPU. On the web each worker keeps its own device. A device per guest natively is
  set aside in plans/deferred/gpu_devices_per_guest.md.
- **Headsets:** the host creates its device through OpenXR, which a headset requires, only when
  `BEUI_LAYERS=xr` is set.
- **Late latching:**
  - The host owns small buffers that the root guest's pipelines bind.
  - For an XR frame it holds the root guest's final submit, writes the latest predicted poses
    into those buffers, then submits.
  - Space draws laser beams in controller space from the latched pose. It finds where each beam
    meets a panel in a compute pass that reads the same buffer, so both the beam's angle and its
    length are current.
  - Deciding which panel a press goes to uses last frame's pose.

Built (step 4e1): natively a staged app the root spawns draws on the host's device, so what it
presents never leaves the GPU. `be_wasm_host::sandbox::Config::display` gives it the device, which
the root's sandbox passes (`Server::with_display`, from `Root::start`) and an app's sandbox never
does. Each `Instance` keeps the texture each of its surfaces presented last (`Presenting` reports
them as it steps, `PresentedTexture`, as it does for be-host-runtime's apps), and the root names one
in its layer list as `Surface::Screen { instance, surface }`, `instance` being its `instance`
resource's op, which `Root::surface` resolves on the host's side.

## Space and headsets

Space (`beui-layer-space`) moves into a guest of its own. While it is on, it is the root and drives
the compositor. Neither the compositor nor any app knows about VR.

- **Driving the compositor:** they are two instances, and the host runs both on its frame
  thread. Space's frame asks for the compositor's frame through an import, an async op like
  any other, and returns `Pending` naming it. The host then calls the compositor's resumable
  frame export, which may itself return `Pending` while it waits for its children, and calls it
  again as they answer. When the compositor finishes, the host resumes Space's frame with the
  result. All of it happens within one host frame, so a compositor change still reaches the
  headset in the frame that made it.

- **Windows:** Space serves the compositor the same window interface the host serves, as its beui
  `Layer` does today (`WindowHosting::Any`): each window the compositor opens becomes a panel, and
  a dock tab popped out becomes a panel rather than an OS window. The simulator is one real
  window.
- **Pixels:** for each window the compositor opens, Space opens an offscreen window of the
  host's and answers the compositor with that window's id, so the ids the compositor uses are the
  host's own. The compositor returns its layer list for that window to the host, as for any
  window, since the host ran its frame. The host composites the list into the panel's texture,
  only when it has damage, and hands Space the texture by handle on the host's device. A panel
  the headset shows as a composition layer is composited straight into that layer's swapchain
  image, so nothing is drawn twice. Space draws the other panels into the eye
  buffer from their textures, with mipmaps, so distant text doesn't shimmer. It never reads an
  app's surface itself. WebXR is not part of this plan
  (plans/deferred/vr.md, M11).
- **Input:** Space's window takes all input, with the headset's controllers. Space ray-tests its
  panels for a window and a point, runs the forwarding router with a 2D test over that window's
  layer list, and has the host deliver each event to the surface it picks. Text comes from beui's
  on-screen keyboard, since the OS input method cannot show in a headset.
- **The host's part:** OpenXR, as beui-layer-xr without its `Layer` wrapper: the frame loop and
  poses, swapchains, and submitting the quad, cylinder and projection layers Space describes.
- **Menus and popovers** are windows of their own already (roles `Popup` and `Keyboard`,
  guides/beui/space.md), so Space places them as panels of their own. Drawing a window's layers
  apart in 3D is not planned.

## The block stack

The block stack runs on its own thread, as it does natively today (`be-host-stack/src/worker.rs`,
the peer's loop). The root guest spawns it through the sandbox API as an instance of its own, with
its own memory, so nothing is shared between it and the compositor: they talk only through messages,
the commands and change notices they use today (`ChangeWatch`). Neither ever spins or waits:
the block stack is a single-threaded guest (decisions/guests_are_single_threaded.md) whose
executor yields when it has nothing to do and is stepped again when one of its ops answers (a
frame, a socket, a timer), as every guest is, and the compositor's main thread never waits. The web's stack worker (`web/be-worker.js`) already has a memory of its own and
talks to the page by messages, and the page takes only std's locks, which it never finds held
(decisions/the_web_page_never_waits.md); this step makes that worker an instance the root guest
spawns, natively too. The host does not know what the instance is; it only serves the capabilities
the root guest grants it. If it traps, the root guest ends the app, as a panic does today.

be-block-client, be-host-base and be-host-stack already run as wasm on the web: SQLite on OPFS,
and the browser's WebSocket and `fetch`. They gain a backend over the host's capabilities and drop
the native tokio, rustls and tungstenite path, so each has one transport.

- **Files:** a WASI preopen natively, OPFS on the web.
- **Network:** WebSocket and HTTP. Natively the proxy credential header is allowed; the web
  refuses it, as a browser does.
- **Apps' block calls** reach the root guest, which passes them to the block stack as messages,
  so a slow query never holds up a frame. The block stack keeps the per-app rules the host
  enforces now.
- **Local accounts** need no server (guides/hosting.md, Local accounts and the default server), so be-server leaves be-host.
- **Without a UI:** for Android push and background sync the host starts the root guest through
  an entry point that spawns only the block stack and starts no UI. Measure its memory.
- **Smaller updates:** the web's page gets the block stack's state today as a copy of the
  worker's `Seen`, and an update sends whole what is not a persistent map, and a map's changed
  entry whole: an open block's `Content` on each of its edits, the outbox and the owing lists
  on each change, and an editor's queued frames. Whatever the root guest and the block stack
  exchange instead, send content as its edit (the block's own operations or a byte delta), or
  keep a value's `Arc` identity across updates so one the block stack did not replace is never
  sent again.
- **Native builds:** the crates stay portable, so their native tests, be-server and the CLIs keep
  building natively.

Costs:

- **Build time:** `./scripts/verify` gets slower, since the block stack and SQLite are compiled to
  wasm on top of the native builds the tests need.
- **Run time:** wasm runs roughly 30% slower, which native guests could later win back.

## Other moves

- **Paintings:** `drive paint` and the host tests compare beui paintings of the whole window. The
  compositor assembles that painting from its own and its children's paintings, placed by its
  layer list, so paintings stay independent of the machine. `drive tree`, `find` and pressing by
  name read the root guest's accessibility tree.
- **Pan and zoom:** the camera (`src/compositor/editors/camera.rs`) moves into the compositor,
  which keeps fitting and per-block "moved" memory. decisions/pan_and_zoom_camera_belongs_to_the_host.md
  becomes "the camera belongs to the compositor". An editor still never keeps its own camera.
- **Accessibility:** the compositor grafts the apps' trees, taking the host's renumbering and
  repair code with it. The host passes the one tree to its AccessKit adapter and routes actions
  back.
- **Sound:** decoding (rodio in `be-host-audio`) moves into guests, and the host
  offers PCM output. Hardware video decoding into textures, if it comes, stays in the host.
- **The clock:** the host owns the frame clock and hands it to every guest directly. drive's
  stopped and hurried clock, its pinned wall clock and `STOPPED_CLOCK_FRAME_BUDGET` apply to all
  guests alike. With a headset, the clock is `xrWaitFrame`'s predicted display time.
- **Memory:** the compositor decides which idle apps to stop. The host enforces hard limits and
  reports memory pressure.
- **The HTML core:** on the web the compositor and shell still draw to canvases, as be-host does
  today. Moving them onto beui's HTML core (VISION.md, beui on the web is the DOM) is left to a
  later plan.
- **Starting early:** be-host starts a restored workspace's apps before its window
  (decisions/host_startup_overlaps_app_loading.md). Once the root guest spawns apps, the host
  starts the root guest that early too, so it can spawn them before the window opens. Until
  the window and the GPU exist, the root guest can only spawn and link apps: it cannot make
  surfaces or draw.
- **Locking:** after a resume or a lock request, the host shows nothing new until the root guest
  commits a frame it marks as locked.
- **Desktop interfaces:** be3:desktop's shell-only interfaces (`shell_only` in
  `be-host-runtime/src/published.rs`) are served to whichever child is the shell.

Decisions to rewrite when this lands:

- decisions/pan_and_zoom_camera_belongs_to_the_host.md
- decisions/beui_product_specific_components_live_in_the_product.md (`LockScreen`,
  `KeepChanges` and the notices move from be-host to the compositor)
- decisions/beui_facade_excludes_the_engine.md (the app runtime uses beui-host's engine)
- decisions/app_tests_run_as_wasm_guests.md (the host's own crates paint natively)
- decisions/app_frames_split_into_layout_and_present.md (the compositor runs the rounds in its
  resumable frame, not the host)
- decisions/beui_space_keeps_one_renderer_per_texture.md (the host composites Space's panels)
- decisions/host_startup_overlaps_app_loading.md (the root guest starts apps, so it starts before
  the window)

## Steps

Each step lands on its own.

1. Built: the sandbox API for modules from bytes, natively, and the remapper on it (its fuel
   became a time limit, past which its isolate is terminated).
2. Built: spawning staged apps by app id, with their manifest's libraries and WASI and no
   display.
3. Built: the layer list and the forwarding router, and how native and the web realize them,
   with the host's current UI as their only producer, so nothing changes visibly (The layer list
   and Input say what is left for step 4).
4. The synchronous, resumable root entry and the compositor in it, in sub-steps that each land
   on their own and keep be-host working, with nothing changing visibly:
   - 4a. Built: the root entry natively (The root guest): `be3:root`, `Root` running a root
     inline and serving it the sandbox and the frame's deadline, and the layer list as the
     frame's answer, tested with a root that settles one child. be-host runs no root yet.
   - 4b. Built: the host draws the layer list in a pass of its own: its UI painted to a texture as
     `Surface::Root(0)` (and `Root(1)` for what lies over anchored views, as the web stacks
     `#layers`), app surfaces composited from the list, one list per OS window, program windows
     as `Surface::Host`, the e-paper damage from `WindowLayers::damage`, a radius per corner in
     the texture quad, and restacking damaging only the pairs that overlap and swapped order.
   - 4c. Built: the router replaces beui's forwarding over beui's catchers (Input, Built
     (step 4c)): beui-core's forwarding catchers route through `Router`, with beui's hit test
     as its `HitTest`, so its rules live in one place; nothing changes visibly.
   - 4d. Built: the web's half of the sandbox and of the root entry: the page compiles with
     `WebAssembly.compile` and spawns a worker per instance, and calls the root inline from
     `requestAnimationFrame`, resuming it as its workers answer; tested with 4a's root in
     Chromium.
   - 4e. A surface a guest names, and the app host in a guest, in sub-steps that each land on
     their own:
     - 4e1. Built: a surface a guest names, natively. A staged app the root spawns draws on the
       host's device (`Server::with_display`, which only the root's sandbox has; an app's
       workers still get no gpu), and its presented textures are named to the root only by
       handle: `Surface::Screen { instance, surface }`, whose `instance` is the op of the
       root's `instance` resource, which both sides know it by, and which `Root::surface`
       resolves to the texture on the host's device. The web's half, a child's
       `OffscreenCanvas` named by handle, waits until the page runs a root.
     - 4e2. Built: the host half of the app protocol as a library, `be-sdk-app-host` (no beui
       or block stack, denied both in buck/cargo/layers.bzl; in the be-sdk family, since a
       be-lib crate may not depend on be-sdk-api): be-host-runtime's `Wire`, `calls`, `sent`,
       `session`, the docks' state (`Docks`; be-host-runtime keeps the one it holds) and the
       published interfaces' lookups moved into it, with the platform's be3:desktop offer
       passed in (`Wire::offering`), and be-host-runtime uses it. A sandbox instance keeps a
       surface's texture only until its app lets the surface go: the gpu host reports what was
       released (`Produced::released`). A be-sdk app lets go of every screen surface its new
       layout no longer names (`Surfaces::place` calls `release_surface`), so its instance holds
       only what its layout names; any other guest is trimmed only as far as it drops its own
       surfaces, and then holds no texture its guest does not.
     - 4e3. be-sdk-test on the library, and an editor's watches and a block's content in it, in
       two sub-steps:
       - 4e3a. Built: be-sdk-test's in-process host (`BeuiTest`) runs the editor's wire as
         be-host's runtime does (`Wire`), so its own host-side connection goes: what the wire
         serves itself (published, child-status, dock, block-type and web-view watches, the
         block watches' `next`s, replica streams and sends) it no longer duplicates, and it
         answers the rest from what the wire hears (`Heard`), through the wire's own calls
         (`answer`, `answer_watch`, `relay`, `accepted`, `stream_item`) and at once, as
         be-host's runtime answers them. `Wire` takes any `Sandbox` (be-host-runtime's
         `AppSandbox` over `Server`, an editor test's in-process workers) and tells one published
         watch its value (`set_published`). The generated calls name their op (`Call::op`).
         `link.rs` stays be-sdk-test's store, now answering through the wire.
       - 4e3b. Built: the store trait: be-sdk-app-host gains `blocks`, the host side of
         `be3:blocks` (`Subject`, a watch's dedup, a dispatcher, `call`, `ended` and `answers`,
         over a `BlockStore` trait, and the answers to watches that wait), and every
         `be3:blocks` call goes through it. be-host-runtime's `Instances` implements it over
         be-host-stack, keeping its scope, permission and event policy in its implementation
         (`admit` translates and refuses before dispatch), and be-sdk-test's `link.rs` over its
         `ContentStore`, so its own watch bookkeeping goes. Where it differs: the watches and
         replicas an editor holds are a library type (`EditorBlocks`) that the store keeps where
         it likes (be-host on each instance's entry) and hands the dispatcher (`held`), and the
         store says which instance holds an op (`holder`), since be-host already keeps that map
         for its previews. Two replicas of one block in one editor: frames go only to the
         latest (a host holds one participant per editor and block, so fanning out would mix
         two replicas' acknowledgements), and when it ends the earlier is started afresh from
         a snapshot (`replica_resumed`); a replica ends only once no replica holds its block. be-sdk-test's watches now drop a value they were
         answered already, as be-host's did.
     - 4e4. be-host-runtime's orchestration in the library, with be-host-runtime driving it, in
       sub-steps:
       - 4e4a. Built: pacing and settling, `be_sdk_app_host::pacing`. `Pacing` decides when an
         app is asked for a frame (`ask`, which records the request and says whether to send
         the `Draw` now, later, or once the app's input is taken in) and what its layouts and
         presents count for (`laid_out`, `presented`, `answered`); `FrameClock` keeps the
         display's presents and the host's composites, gives one deadline per host frame
         (`deadline`) and settles against it (`settle`, over a `Settling` the host implements
         with its runtimes and its bell), recording the time waited and the frames over
         budget; `held_behind` orders placers before their children, over any id. The library
         reads no clock: real time comes from the host as a `Duration` since an origin it
         chooses (`Settling::now`, and the deadline it hands back to `Settling::wait`), so
         wasm32 hosts and tests drive it. be-host-runtime keeps which runtimes are asked, their
         placers, its bell and its real-time origin, and sends the `Draw`. Its pacing
         tests moved with it. No geometry was involved.
       - 4e4b. Built: the layout and present holds, `be_sdk_app_host::holds`. `Holds` keeps
         what of a layout commit waits for the present that follows it (`heard_layout` splits
         the commit, with the host saying which children only move; `Laid`), the answers heard
         after it, and the counts that release them (`release_presented`,
         `waits_for_children`); `Shown` keeps the anchored views a layout closed until the
         frame that closed them is drawn (`place`, `closed`) and the last frames of views left
         out (`keep_left_out`, `release_kept`, `MOST_KEPT`), for a host that holds the
         textures; a present taken in (`presented`) or a frame shown (`frame_shown`) says what
         may go (`Release`), rather than the host asking; `Presents` the damage of the
         presents since the last frame shown. be-host-runtime drives them, and keeps the frame
         held for children, the presenter's state and the instances they consult. These use no
         geometry either, only be-sdk-api's placements.
       - 4e4c. Built: grafting the accessibility trees, `be_sdk_app_host::accessibility`.
         `Graft` (beui-core's `Embedded`, moved) keeps one screen's AccessKit tree as its app
         describes it, cuts it into a tree, renumbers it into a document of the host's ids
         (`DOCUMENT_SHIFT`, which be-host-runtime checks against beui's at compile time), and
         sends what changed under a pane placed where the screen is drawn (`grafted`, from a
         `Placing` of be-lib-geometry's `Rect` and `Vec2`; `Grafted`), taking the host's ids
         back to the app's for actions (`app_node`). be-host-runtime keeps one per screen,
         makes beui's `Fragment` of what it sends (`Fragment::new`) and publishes it, and keeps
         the actions, titles and which screens report. A restart now empties each screen's
         pane until the new run describes it (`restarted`), where before the old run's tree
         stayed. be-lib-geometry needed nothing new: the graft makes AccessKit's `Affine` and
         `Rect` itself. Its tests moved from beui-host, checking the nodes rather than a dump.
       - 4e4d. Built: restarts, `be_sdk_app_host::run`. `Run` is one run of an app as its host
         keeps it: the session, the calls queued for it, the holds, the shown frames, the
         presents, the pacing, the screens and paintings asked for, and what it was told
         (`tell`: the fonts once, then whether to describe, the preferences and the UTC offset
         whenever they change, all but the preferences once it runs). `restart` is the one call
         that says what a restart keeps, resends and drops, given the new session, the host's
         `Docks` and what its views described (`Descriptions`, which be-host-runtime's
         `Instances` implements over each screen's `Graft` and each view's actions); the pieces'
         own `Holds::clear`, `Shown::clear`, `Pacing::reset`, `Docks::restarted` and
         `Graft::restarted` are the library's own now. be-host-runtime keeps one `Run` per app
         and drives it. What stays with the host: the wire, which lives with the backend because
         it is bound to the worker and sandbox the backend starts and is made afresh with each
         start; the presenter's textures, the frame held for children and the surfaces drawn,
         which hold the GPU's; the font fallbacks, which read the host's fonts; and
         `Instances::reopen`, which takes back what the block stack, the input forwarders and
         the revision previews gave the old run. The library tests a restart over a `Run` and a
         stand-in for the host's views; be-host-runtime's restart tests stay, since they test
         what `Instances` sends again, and restart through `Run::restart` as `Runtime` does.
         Left for 4e5, so a root built on the library does not copy them, and done in 4e5a:
         `Runtime::layout` and the pattern of sending calls and asking for a frame if any were
         sent.
     - 4e5. A root built on the library embeds an editor without the host's compositor, shown by
       a host test, and the root gets its `input` export, routed by `Router` over its last
       list. be-host runs it through a run option that starts a root module in place of its
       own UI: the path 4g turns on and makes the default, not a test-only fork 4g replaces. In
       sub-steps:
       - 4e5a. Built: what a root must not copy, and the root's input. `Run` keeps the app's
         layout (`Run::layout`, which `place`, `lay_out`, `placement` and `retained_surfaces`
         read with `Shown`; a restart empties it), and sends: `send_for_frame` asks the app for a
         frame if it sends anything, readied for the wire by the host's closure (be-host
         translates ids and holds what waits for a report, or drops all of it for an app that
         failed), `queue` sends without asking, and both answer what to send now, everything
         queued once the session runs (`deliverable`). be-host-runtime's `need_if` and
         `send` pairs are its `send_for_frame`. `be3:root` gains `input.deliver(window,
         events)`, the window's input as be-lib-ui-types' `input::encode` bytes (be-wasm crates
         may use only be-wasm ones, as the layer list's bytes already are), which `Root::input`
         starts natively and on the page; the root takes it in with the frame being drawn, or
         else the next one, so it routes by the layers it drew last, and answers once it has
         routed (the host keeps each call until then). be-wasm-root-testing's
         root routes it with a `Router` per window over that list and sends its child what lands
         on the child's screen, in the child's coordinates; its test presses on the child and
         drags off it, and the child hears both, the drag held by the press.
       - 4e5b. Built: a root built on the library embeds an editor. `crates/be-sdk-root` is the
         library a root links (a be-sdk crate, since be-sdk-app-host is one; a root linking it
         is an app's module or a be-sdk test crate's, so the be-wasm layer rule needed no
         change, and like be-sdk-app-host it may not use beui or the block stack). For each app
         it spawns, `Embedded` holds a `Wire` over the instance's channel, which a task on the
         root's executor hears, and a `Run` with its session, pacing and holds: it queues the
         editor's opening and `Screens` until the hello, asks for a frame when the pacing says
         one is due (`Embedded::frame`, which the root races against `host.deadline`; one still
         in flight is waited for), and names each screen it painted by handle in its layer
         list (`Embedded::layer`, scaled from the surface's pixels to the screen's points). The
         pacing alone says whether a frame is in flight (`Pacing::in_flight`), so one unanswered
         past `FRAME_TIMEOUT` is asked again. When the last `Embedded` of an app goes
         (`Embedding::remove` lets go of the embedding's), the task hearing it lets go of the
         instance, which stops it, even if the app sends nothing more.
         `Windows` keeps a `Router` per window over the last list; input for a window the list
         leaves out routes against the layers it had last, and one never drawn against none,
         never dropped, and a window's router goes once the list leaves it out and no press on
         it is held (`Router::holding`), and the surface it had focused hears `Focus(false)`.
         `Embedding` forwards what lands on a screen as `AppCall::Input` in the screen's points
         (a screen that went still hears what ends a press or the focus, so its app holds
         nothing pressed), and answers what lands on the root's own surfaces. It refuses at
         once what it serves no app yet (block calls, host services, the network, debug,
         published calls and the shell but `tell`; `Wire::refuse_unserved`), and restarts
         nothing: an app that stops reports why (`Embedded::failure`). `Wire::send` now sends
         `Outbound`s for every host. be-sdk-root-testing is a root built on it; be-wasm-root-host's
         test spawns the triangle (whose `connect` reads nothing) on a stand-in device and shows
         its screen after the hello, `Screens`, `Draw` and the commits, by the handle
         `Root::surface` resolves to the texture it presented, at the size asked for and at a
         raster of 2 (the layer scaling it by half), answers the next frame at once with no
         frame due, and stops the app once the root lets go of it. `Embedding::input` reaching
         an app is tested only through `Windows` until step 5 gives an editor content that
         answers input visibly.
         be-wasm-root-testing's root routes with `Windows` too. An editor that answers input
         visibly needs content, so a store in the root (be-sdk-app-host's `BlockStore` over type
         modules it spawns) waits for step 5; until then 4e5's "input routed by `Router`" is
         shown only on be-wasm-root-testing's root. Left for later: the fonts, preferences and
         UTC offset an app is told (`Run::tell`), children an embedded app places (the holds'
         layouts are let go unapplied), restarts, and the workers an app starts (its wire
         serves it no sandbox).
       - 4e5c. Built: be-host's run option that starts a staged root module in place of its
         own UI, `--root=APP` (`crates/be-host/src/root.rs`), on be-host's startup path and
         window (`beui_host_window::run_program`, as its own UI runs). `APP` is a staged app whose
         manifest says `"root": true` (`AppManifest::root`: no editors, block types or host
         components; decisions/a_root_is_a_staged_app_flagged_root.md), whose entry point
         loads as a pure guest and starts as `Root` on the window's device, spawning the apps
         it embeds as be-host finds every app (`staged_app`). Each host frame hands it the
         window's input since the last (`Root::input`; through beui's catcher and `Replay`
         until 4f1 gave it the platform's own), asks it for a frame by the deadline be-host's own UI keeps
         (`FrameClock`, so with drive's clock stopped `STOPPED_CLOCK_FRAME_BUDGET`), and draws
         each `Surface::Screen` or `Anchored` of its list from the texture `Root::surface`
         resolves, with `compose::quad` in a drawing filling the window; the root's own
         surfaces are the window's plain background. A root that fails to start or stops
         closes the window, and be-host exits saying why.
         The host draws on demand: `frame-done` gained `next`, the frame clock's time the root
         wants its next frame for (none while it wants none), and `owed`, whether it owes work
         now, which be-sdk-root answers from its apps (`Embedding::wants`: an app starting or
         shutting down owes its hello or its going and wants a frame by `FRAME_TIMEOUT`; one
         that runs and draws owes a frame due or in flight, wants one at once while one is
         due or it animates, and otherwise when its pacing says; one with no surface, closed
         or stopped wants and owes nothing). `Root::on_wake` tells the host whenever the
         root's bell rings between frames, so what a child sends is stepped at once. be-host
         asks for the repaints `next` says and is busy only while the root owes something, so
         drive settles on an animating root as on an animating app.
         The host test `a_root_in_place_of_the_hosts_ui_shows_the_editor_it_embeds` stages
         be-sdk-root-testing as a root (an `APPS` entry may name a package's label) with the
         triangle, drawn through lavapipe, and reads the window's pixels (`HostTest::shot`):
         the background where the root drew nothing, and the triangle's colours where its
         screen lies.
         `--root` runs none of the host's core: no data directory or its lock against a second
         be-host, no block stack, workspace or accounts, no screen lock, no OS services
         (be-host-wayland, be-host-services) and no drive commands beyond beui's own. 4g must
         bring back under this program what the host keeps (What the host keeps) before it
         makes the root the default; until then `--root` is refused as a login session
         (`BEUI_PLATFORM=drm`), which would have no lock screen.
         Left for later:
         - A painting of what the root shows (Other moves, Paintings), so the test compares
           pixels rather than a snapshot.
         - The frame clock measures no composite time (`FrameClock::settle` is never called),
           so its deadline assumes the default.
         - A replaced device stops the root rather than moving it, so a replaced renderer
           (device loss) quits be-host under `--root`. Every host but Android's ships be-root
           since 4g7g2d.
         - `--root` on the web (4g7g2c): be-host's web build runs no root yet (the web `Root`'s
           `on_wake` came with 4g7g2c3).
   - 4f. The router over the layer list:
     - 4f1. Built: raw input to the root. beui's `Program` gained `input(window, &Input)`, which
       the runner offers each of the platform's inputs, in its window's points, after the
       layers' and before the intake makes the document's events of it, on every platform the
       runner drives (winit, the web, Android, DRM, headless, drive's taps); what the program
       takes no document hears. be-host's `--root` takes all of it and hands it to the root by
       window (`Root::input`, the main window as none), so the root routes the platform's own
       input with `Router`: IME pre-edit and composition, raw touches and pens, hover and
       presses held outside the window, every window's. Its catcher, `Replay` and focusing the
       catcher on show went; keys the root does not route reach nothing in be-host, and beui's
       own chords (the inspector's) do not reach beui under `--root`. `frame-done` gained
       `ime`, the input method's area in the window's points (`ImeArea::encode`), which
       be-sdk-root answers from the focused screen's window requests through its layer
       (`Embedding::ime`, `Windows::focused`) and be-host sets as the window's. The host test
       `a_root_in_place_of_the_hosts_ui_hands_its_editor_keys_presses_and_touches` presses,
       types and taps on the triangle's screen, which tints itself by the input it heard
       (`Heard::tint`), and beui-host's
       `a_program_takes_the_platforms_input_before_its_document_hears_it` tests the hook;
       be-sdk-root tests the IME area's mapping (`ime_in_window`) and the focus, but no test
       shows an app's field reaching the window, since no app a root embeds edits text before
       step 5. (Its inputs' timestamps and every sample came with 4g1.)
     - 4f2. Merged into 4g. It would have routed be-host's own beui UI through `Router` over
       the last committed `WindowLayers` while that UI still lives in be-host, which 4g then
       deletes, so most of it would be thrown away. Instead each area of the host's UI declares
       its layers' `LayerInput` (hit and gesture areas, `captures`, `focuses`, `placer`) and the
       chords it takes as it moves into the root, whose `Router` already routes all raw input
       (4f1).
   - 4g. The compositor moves into the root: `src/compositor`, `src/ui`, the camera and
     be-root-accounts-ui, talking to the native block stack by the messages it uses today
     (`ChangeWatch`) until step 5 moves the stack. drive's commands split as The root guest
     says. be-host runs the root through 4a's entry, draws its layer list (4b) and routes by
     its declared input, and its own beui UI goes. Each area brings its declared input as it
     moves (4f2 merged into this step). In sub-steps, an area at a time:
     - 4g1. Built: what the root needs before any of the host's UI can move into it.
       - The root's own surfaces. A pure guest may be given the host's device
         (`be_wasm_host::Host::with_display`; be-wasm-host offers it the gpu imports then,
         never fast ones, since its memory is its own), and the root draws on it as an app
         draws its screens, through `be3:gpu/host`'s surfaces; its layer list names each as
         `Surface::Root(id)`, which `Root::own_surface` resolves to the texture it presented
         last (its generation changing only when it presents again), and be-host's `--root`
         draws it as it draws a screen. `Root` keeps what each own surface showed when last
         presented, as the sandbox keeps a child's, so one configured afresh (resized) shows its
         last frame until it presents again, and one never presented shows nothing. be-sdk-root's `OwnSurface` configures one, draws it
         (`fill`, or `acquire` and `present`) and names it as a layer. be-sdk-root-testing
         fills its own with `ROOT_COLOR`, under the triangle's screen; be-wasm-root-host's
         `a_root_draws_its_own_surface_on_the_hosts_device` and the host test
         `a_root_in_place_of_the_hosts_ui_shows_the_editor_it_embeds` check it, the second by
         the window's pixels: the root's colour beside the screen and through its clear
         corner, the window's background past the root's surface. The root draws with
         wasi:webgpu's raw bindings (be-wasm-gpu-abi), not wgpu: a root linking wgpu needed it
         built for a pure guest, which 4g2 settled by linking a root as an app is.
       - The gpu shim got a plan and a platform of its own (`wasm32_bindgen`, the `bindgen`
         constraint): in the shared wasm32 plan its `wgpu` feature reached be-wasm-gpu-abi, so
         a root that called the gpu linked wgpu and web-sys, whose wasm-bindgen imports a pure
         guest cannot load.
       - `be3:root`'s input pieces, each the smallest form the protocol takes: `frame-done`
         gained `every-sample`, `cursor` (a CSS cursor name, be-lib-ui-types'
         `CursorIcon::name`) and `pointer-locked`; `input.deliver`'s events are
         be-lib-ui-types' `Timed`, each with the frame clock's time it was sampled at, in
         nanoseconds, when the platform said, which beui's `Program::input` now hands a
         program. be-sdk-root answers them from its apps (`Embedding::requests`; the pointer
         lock granted to the focused screen that asks in `Embedding::drew`, through
         `Windows::lock`), sends an app's input with its time (`TimedInput::time_micros`) and
         every sample while its screen asks, and be-host sets them as beui's window requests
         after the document it shows the frame in. A sample's time is real time from the frame
         clock's origin, so under drive's stopped clock it can be later than the frame's. A lock
         the platform released (Esc, or the system taking it back) or a focus change took away
         is granted again only once the screen stops asking and asks anew, as a browser wants a
         fresh request, so the stale request of an app that has not laid out since does not
         take the lock back from the user (`Windows::lock`). There is no intercepted-chord list in
         `be3:root`: the root takes every key before beui sees it, so its own `Router` holds
         its chords (Input, Keys). be-sdk-root tests the times, the lock and the requests
         (`each_delivery_carries_the_time_its_input_was_sampled`,
         `the_focused_layer_that_asks_holds_the_pointer_lock_until_it_stops_asking`,
         `a_window_asks_for_what_the_screens_it_shows_ask_of_theirs`), and be-wasm-root-host
         that they cross `be3:root` with be-wasm-root-testing's root, which asks for the
         crosshair over its child, the lock while its child has the focus and every sample
         while it shows it, and marks the time of the last input it routed to the child.
       Left for later: no test shows be-host honouring the cursor, the lock or every sample,
       since no app a root embeds asks for them before step 5 gives one content (the triangle
       asks none); and the web's half of a root's own surfaces, since no page runs a root yet.
     - 4g2. Built: beui in the root. A root is a linked guest, built and loaded as an app is
       (decisions/a_root_links_beui_as_an_app_does.md): `app_module` in the `wasi-guest` plan,
       linked against base and beui, which be-host loads with `be_wasm_host::Host::new` on the
       window's device (sharing each library's compile with the apps) and `Root` steps inline as
       before; only be-wasm-root-testing, which draws no UI, stays a pure guest. A pure root was
       rejected: it would be a second build of beui and wgpu for a triple no app uses.
       `crates/be-sdk-beui-root`'s `BeuiSurface` draws a beui document on one of the root's
       `OwnSurface`s: beui's runner runs it as a program whose one window is the surface, beui's
       wgpu renderer draws it over be-wasm-gpu-guest's `custom` backend on wasi:webgpu into the surface's texture
       (`be_wasm_gpu_guest::texture`), and it hears what the router lands on the surface
       (`Embedding::input` and `drew`'s `own`) in its points. `BeuiRoot` is what a root's surfaces share: the device, the
       fonts and the host's clocks, pinned as beui's now each frame, so a document reads no
       clock of its own; a surface draws when it heard input, was woken or a frame it asked for
       is due (`BeuiSurface::next`). `be3:root` gained what any framework needs, nothing beui's:
       `host.fonts`, the fonts the host bundles as the app protocol's own `Fonts` (moved into
       be3:ui, which beui shares, so beui-font-skrifa's `FontSources::of_faces` reads it), encoded
       (be-host's `be_host_runtime::bundled_fonts`, which it tells its apps; `Root::with_fonts`),
       which the root asks once and draws its text in; `frame-request`'s `wall-clock`, the
       host's wall clock (drive pins it);
       and the export `paintings`, what its own surfaces
       painted in beui-paint-format's `ScreenPaintings` keyed by surface id, as `be3:debug`'s
       `paintings` is for an app, which `drive paint` under `--root` asks for
       (`Root::ask_paintings`, `take_paintings`; be-host is busy until it is answered) and places
       where the layers show those surfaces. be-sdk-root-testing fills its own surface with
       `ROOT_COLOR` and draws a strip over it with beui's styled components, `TEXT` in the
       host's fonts above the triangle's screen (styled components take theme roles, never a
       raw colour, so the exact colour the tests read is the root's own fill);
       be-wasm-root-host's `a_root_paints_its_own_surface_with_beui_in_the_hosts_fonts` reads its
       glyphs from its painting, and
       `a_roots_document_draws_again_when_the_frame_it_asked_for_comes` that a timer on the host's
       frame clock redraws it when the frame it asked for comes, and the host test
       `a_root_in_place_of_the_hosts_ui_shows_the_editor_it_embeds` reads the text's pixels and
       snapshots the painting.
       Left for later, and what it changes for 4g3 onward:
       - Missing characters (an app's `MissingCharacters`, and a `BeuiSurface`'s own) have no
         host call yet: a `host.fallbacks(characters)` would answer from the system's fonts, as
         be-host-runtime's `Fallbacks` does. (The apps a root embeds are told the faces
         `host.fonts` gave since 4g3.)
       - `drive paint` leaves out the app screens a root embeds: their paintings come through the
         root (Other moves, Paintings), which needs `Embedded` to ask its apps for theirs.
       - `drive tree`, `find` and pressing by name do not reach the root's beui document: its
         accessibility tree is not published through `be3:root` yet.
       - `BeuiSurface`'s window offers no clipboard, file dialogs or input method: each area that
         moves (dialogs in 4g4, the lock screen's password field in 4g6) needs the host's half
         of it through `be3:root` or the sandbox, as be-host-runtime serves an app's. (4g4
         built the clipboard and the input method; file dialogs are still left.)
       - A frame of the document is drawn whole (`Repaint::Region` of the surface), not by its
         damage: the surface keeps no record of which older frame its texture holds.
       - On the web, a linked root needs the page to link its libraries on the main thread with
         `dylink.js` and `wasi.js`, which only an app's worker does today; no page runs a root
         yet.
     - 4g3. Built: toasts, shown over everything, on a layer of the root's own that is hit only
       where a toast is and never focuses; they need nothing from the block stack. What they
       show is the host's own notices (be-host-base's `notices`: what of its own failed, or why
       it refused something), which `be3:root` carries as data, nothing beui's: `host.notices`
       is a watch, answering the notices (each its id, message, whether it says something
       failed, and its actions' keys and labels) once they differ from the generation the root
       saw, so the root hears each change rather than asking again; `host.answer-notice` hands
       back what the person chose, an action's key or none to dismiss it, which the host does,
       since copying a report and opening a link are the platform's (be-wasm-root-host's
       `Root::show_notices` and `take_answers`). be-host's `--root` hands the root
       be-host-base's notices whenever they changed (`notices::generation`, which be-host's own
       UI reads too; a notice shown wakes the window, through the host's waker it now installs)
       and dismisses, copies or opens what the root answers; the keys and
       labels are be-host-base's (`Notice::actions`, `COPY_REPORT`, `OPEN_LINK`), which
       be-host's own UI reads too. be-sdk-beui-root's `BeuiSurface` gained `overlay_area`,
       where its document's overlays take the pointer (beui's `Document::overlay_rects`), in
       the surface's pixels: as a layer's hit area, a document showing only overlays over a
       clear window is hit there alone; and `enter`, which sets the signals a document reads
       from outside. be-sdk-root-testing draws its host's notices as styled `Toasts` at the top
       right of a surface of its own (`TOAST_SURFACE`), listed as `TOAST_LAYER` over
       everything only while one shows, with `overlay_area` as its hit area and
       `focuses: false`; a toast dismissed, or gone when its time is up, it answers with no
       action. be-wasm-root-host's
       `a_root_shows_its_hosts_notices_as_toasts_hit_only_where_they_are` shows a failure with
       a report and a refusal, checks the layer is on top, hit at the toasts and not past them
       (where the strip of text under them takes a press), and never focuses, snapshots the
       toasts, presses the failure's action and close button through the root's router, which
       answer its key and a dismissal, and sees the refusal answered as dismissed once its time
       is up.
       With it, of 4g2's leftovers: the apps a root embeds are told the fonts `host.fonts` gave
       (`Spawn::fonts`, told once the app runs, with UTC as the offset since the root has no
       offset from its host yet).
       Left for later:
       - The apps a root embeds are told UTC as their offset: `be3:root` carries no UTC offset
         from the host yet.
       - No host test shows a notice under `--root`: nothing under it reports one yet, since
         it runs none of the host's core. A notice's account (one the server keeps, which
         dismissing dismisses on every device) is not dismissed on the server under `--root`,
         which signs in no account.
       - The slow save's toast is the block stack's (saving, 4g6), and the desktop's
         notification toasts are the desktop app's own.
       - `drive tree`, `find` and pressing by name still do not reach the root's documents, so
         a toast's live region reaches no screen reader under `--root`, and tests press its
         buttons only by position; and `drive paint` still leaves out the app screens a root embeds. Both
         need `be3:root` to carry the root's accessibility tree and its apps' paintings.
     - 4g4. Built: dialogs, a scrim layer that `captures` presses and dismisses, the dialog's
       layer above it, Escape among the chords the root intercepts while one is open, and the
       platform's own dialogs (files) still the host's. With them, of 4g2's leftovers, the
       host's half of the clipboard and the input method for a root's own documents. Escape is
       the dialog's own while it has the focus, so a popup inside it takes the key first, and
       the root's, intercepted, while the dialog is open and the focus is elsewhere.
       `be3:root` carries the clipboard as data, nothing beui's: `host.copy` puts a copy's
       items on the host's clipboard (each the app protocol's `ClipItem`, encoded, as `fonts`
       is), and `host.paste` asks for the first of some formats it holds, which the host
       answers once its platform read it, in a later frame if need be
       (be-wasm-root-host's `Root::take_copies`, `take_pastes` and `answer_paste`); the host
       trusts its root with the clipboard as it trusts no app, and a root never relays these
       calls for an app it embeds. `host.paste-shortcut` says whether the host delivers Ctrl+V
       as a paste itself (a web page does), so a root's document does not ask again
       (`Root::with_paste_shortcut`, `BeuiRoot::set_paste_shortcut`). The
       input method needed nothing new in `be3:root`: its events already reach the root as
       input, which the root's router hands its focused layer, and `frame-done`'s `ime` names
       the focused field's area. be-host's `--root` puts what the root copies on the window's
       clipboard (`Context::requests().copy`) and reads each paste there (`requests().read_clipboard`).
       be-sdk-beui-root's `BeuiSurface` window copies and pastes through those calls, says the
       host shows the keyboard, and answers its focused field's input method area in the
       window's points (`BeuiSurface::ime`). be-sdk-root's `Embedding` gained `intercept`
       (the chords its own layer takes ahead of the focus, in every window, new ones too),
       `focus` (moving the keyboard to a layer, or from all, telling both; a layer not drawn
       last cannot take it) and `focused`; a focused layer a list leaves out loses the focus,
       so a later layer with its id never takes keys it was not told it has.
       be-sdk-root-testing opens a dialog on F2, which it always intercepts: a scrim
       (`SCRIM_LAYER`, its own surface filled with `SCRIM_COLOR`) hit nowhere, capturing
       every press for `ROOT_LAYER`, its placer, and never focusing, and over it the dialog
       (`DIALOG_LAYER`), a styled `DialogBody` with a name field in a card that fills its
       surface, which closes on Escape; Escape is intercepted while it is open and the focus
       is outside it; once drawn it takes the focus and
       hands its host the field's input method area, and closing (the scrim, Escape, Cancel
       or Rename, which shows the name in its strip) gives the focus back to the layer that
       had it. be-wasm-root-host's
       `a_dialog_shows_over_its_scrim_which_captures_a_press_beside_it_and_closes_it`,
       `escape_closes_a_dialog_that_has_the_focus` and
       `typing_through_the_input_method_reaches_a_dialogs_field_and_the_clipboard_is_the_hosts`
       check it through `be3:root`, and the host test
       `a_root_in_place_of_the_hosts_ui_opens_a_dialog_on_the_hosts_clipboard_and_input_method`
       through be-host, with drive's input method and the window's clipboard, a painting of
       the dialog over its scrim, and a key reaching the triangle once the dialog gave its
       focus back.
       Left for later:
       - A lazy clip representation (`ClipData::Lazy`) is not copied: the host never asks
         the root back to render one. A root that copies one would need a `render-clip`
         export the host calls when a paste asks for it.
       - Files: a root's document cannot choose or save one yet, since `be3:root` carries
         no file dialogs; the platform's stay the host's, so they want a host call each, as
         be-sdk-beui-platform's `pick_file` and `save_file` are for an app.
       - be-sdk-root-testing's scrim layer captures presses across the whole window (it is
         hit nowhere and captures, so any press that misses the dialog goes to its placer),
         but dims only its fixed `SIZE`, as its own surface does. A root that follows its
         window's size (4g7) sizes its scrim's surface with it.
       - The dialog's surface has a fixed size its content fits (`DIALOG_SIZE`), not its
         content's own height: `BeuiSurface` cannot measure its document yet, which a
         surface sized to a card would need.
       - Intercepted chords are the same in every window (`Embedding::intercept`): a dialog
         in one window takes Escape in all of them while the focus is outside it. Chords per
         window come with the compositor's own windows (4g7).
       - `drive paint` must place a root's surfaces with their layer's opacity before any root
         fades a layer; until then a root draws transparency into its surface, as the scrim's
         fill does.
       - A clip of `be3/blocks` reaches the root, and the host from it, with its block refs
         untranslated: a root's own documents name no blocks before the block stack is the
         root's (4g6, step 5), which then translates them as be-host-runtime does an app's.
     - 4g5. Built in part: the debug panels' Performance panel, over the read-only statistics
       the host grants (What the host keeps). `be3:root` carries them as data, nothing beui's:
       `host.watch-statistics` says whether the root shows them, and the host measures what
       only they need (its memory) only while it does; `host.statistics` is a watch, as
       `host.notices` is, answering the host's statistics once they change from the generation
       the root saw: its performance rows (the full frame, and each group it times, with the
       latest, average and peak of each) and memory rows, each a heading or a measurement as
       the host words it (`statistic-row`, be-host-base's `PerformanceRow`), and the file its
       memory statistics are written to (be-wasm-root-host's `Root::watching_statistics` and
       `show_statistics`); turning the watch off answers a call still waiting. be-host's
       `--root` samples its memory only while the root watches (a sampler that parks on a
       condition variable while nothing does, and writes no file, unlike the desktop's, which
       samples for good into `memory.tsv`), whose samples wake the window, and hands the root
       be-host-base's performance rows each frame and its memory rows once a new sample came,
       which the root hears only once they changed. be-sdk-root-testing opens and closes a panel of them on F3, which it always
       intercepts (`STATISTICS_LAYER`, drawn with beui on `STATISTICS_SURFACE` at the window's
       right), watching them while it is open and never taking the focus.
       be-wasm-root-host's
       `a_root_shows_its_hosts_statistics_in_a_panel_watching_them_while_it_is_open` shows it
       rows and snapshots the panel, and the host test
       `a_root_in_place_of_the_hosts_ui_shows_the_hosts_statistics_in_a_panel` opens and closes
       it in be-host.
       Carried from 4g4's re-review: a key's repeats and release go where its press went
       (be-lib-input-router's `Router`), so the release of an Escape that closed a root's
       dialog never reaches the layer the focus went back to; the release of a key held when
       the window lost the keyboard goes nowhere; and be-sdk-root's `Windows::drew` forgets a
       layer its list leaves out, so the focus, a lock, a press or a key it held goes to no
       layer that later takes its id.
       Built after 4g6: the memory graph (be-host's `MemoryGraph`). `host.memory-history` is a
       watch of its own, apart from `host.statistics`, whose rows change every frame while the
       graph's points change once a minute: `memory-minutes` carries the minutes measured, each
       `memory-point` its time and resident, anonymous, shared and wasm bytes at the minute's
       peak, and when the latest sample was taken (be-wasm-root-host's
       `Root::show_memory_history`); turning `watch-statistics` off answers a call still
       waiting, as for the rows. be-host's `--root` hands it the points of be-host's own
       `memory::view` once a new sample came. be-sdk-root-testing's statistics panel graphs
       them above its rows as be-host's own does (each line in a colour role, the top the peak
       resident size rounded up to 64 MiB, a gap of more than two minutes breaking a line),
       watching them while the panel is open; the statistics test shows it minutes with such
       a gap and snapshots the graph.
       Left for later:
       - The Block stack panel, whose lines are the block stack's: the root's once the block
         stack is (step 5).
       - The Running apps panel and its kill and crash commands: the apps a root embeds are
         the root's own (`Embedding::apps`), so it lists them itself, once it runs the apps
         be-host runs today (4g7).
       - The panels as the shell's host panels (`HostPanel`), docked beside its editors: they
         move with the compositor (4g7); until then a root shows them as it likes.
     - 4g6. The lock screen, onboarding, saving, keep changes, organization and
       be-root-accounts-ui, over the block stack's messages and the password check the host
       grants.
       How the rest reaches the root (the design, before the slices). Onboarding, saving,
       keep changes, organization and be-root-accounts-ui show what be-host decides today,
       which `App::view` gathers into one `HostUi` each frame and whose commands come back as
       `UiCommand`s. Two kinds of it go two ways, all data and nothing beui's:
       - The platform's own, which stays the host's after step 5, gets a capability of its own,
         as notices, the lock and statistics have: keep changes (the display settings waiting
         to be kept or reverted) is a watch and a keep-or-revert call. Displays never enter
         the core's view.
       - The core's, which leaves be-host only with the block stack in step 5 (its accounts and
         sign-in, the keys, its organizations and sessions, the block stack's status), crosses
         as one watch, `host.core(seen)` answering a `core-view` record with a field per area
         (each the plain data `HostUi` holds for it, block ids as UUIDs, no labels the root can
         word itself), and one command call, `host.ask-core(command)`, a `core-command` variant
         with a case per `UiCommand` an area sends; what it changes reaches `core`. One pair
         rather than a pair per area, since the core moves whole: step 5 makes it the root's
         own and the pair goes.
       What changes often gets a watch of its own, apart from `core-view`: saving (whether a
       change is unsaved, the saves finished), which moves at the rate the person types, is
       `host.saving`. Were it a field of `core-view`, every keystroke would resend the whole
       view (the accounts, the organizations, each one's sessions) and wake every area's
       document; apart, a change of saving costs only itself, and `core-view` changes only at
       the rate its slow areas do. The root splits `core-view` into one memo per area, so an
       area whose field did not change does not render again. A secret the person types (the
       recovery phrase) crosses as `host.unlock`'s password does, once, inside a command,
       zeroed by the host, never in the view. Each area adds its field and its commands with
       the slice that moves it; be-host's `--root` answers what it has, which is nothing before
       it runs the core (4g7): nothing to save, no display waiting, no accounts. be-host's own
       `SlowSave` is a copy of the root's slow save's toast, and be-root's
       `MemoryGraph` and `draw_memory` a copy of be-host's memory graph, until the root becomes
       the default (4g7), which deletes be-host's UI and the copies with it; a crate shared
       for interim duplicates is not worth it. The slices: 4g6b saving (the slow save's toast); 4g6c keep
       changes (the display's countdown); 4g6d the core's view and commands with the changes
       not yet sent and discarding them (the unsent dialog); 4g6e accounts and adding one
       (onboarding); 4g6f organizations, sessions and their dialogs; 4g6g recovery and the
       phrase.
       - 4g6b. Built: `host.saving`, a watch of whether the person's changes are saved
         (`saving-state`: whether some change is unsaved, the saves finished so far, the changes
         not yet sent, and the sync's state), from which the root shows the slow save's toast
         as be-host's own UI does (be-wasm-root-host's `Root::show_saving`). be-host's `--root`
         runs no block stack, so it stays as `be3:root` starts it: all saved. The count of
         unsent changes is a `u32`, which 4g7's host saturates from its `usize`.
         be-sdk-root-testing shows the slow save's toast among its notices once changes stay
         unsaved for `SLOW_SAVE` by the host's frame clock, a finished save starting the wait
         afresh, until they are saved or it is dismissed, and hides it with every toast while
         locked; be-wasm-root-host's
         `a_root_shows_the_slow_saves_toast_while_its_hosts_changes_stay_unsaved` checks the
         wait, a save restarting it, a dismissed toast staying dismissed while still unsaved,
         and the toast hidden while locked, and snapshots the toast.
       - 4g6c. Built: keep changes, as the platform's own capability: `host.displays` is a watch,
         as `host.notices` is, of whether the host asks the person to keep display settings
         that just changed (`display-state`'s `asking`, a `display-question`: its round and
         `revert-at`, the frame clock's time the host reverts them at unless kept, whether or
         not the root answered, as `lock-state`'s `retry-at` is a time the root counts down
         to), and `host.answer-display(round, keep)` answers it; be3:root drops an answer to a
         round it does not ask now, so the host hears only answers to its question
         (be-wasm-root-host's `Root::show_displays`, `take_display_answers`). be-host's `--root`
         manages no displays (the desktop's), so it asks nothing and an answer changes nothing.
         be-sdk-root-testing asks in its dialog's place while the host asks (`KEEP_DISPLAY_TITLE`,
         an alert with Keep and Revert over the scrim, taking the focus), counting down on its
         clock to `revert-at` and answering not kept when it is reached, a courtesy the host
         does not wait for. It keeps the question it heard last, so one asked while the session
         is locked shows once it is unlocked if still asked and not answered; a question
         replaces an open rename dialog, which closes without renaming. Escape and a press on
         the scrim revert at once here, the shortest path for a test root. The real root
         chose the same (4g7a2): be-host's own prompt reverts on Escape and on its scrim
         (`Modal`'s `on_dismiss`), so be-root's does too, though reverting on a stray press
         is harsh and some desktops make the scrim of such a question inert. The host withdrawing the question
         closes it unanswered. be-wasm-root-host's
         `a_root_asks_to_keep_display_settings_its_host_changed` keeps with Enter, reverts with
         Escape and at `revert-at`, sees a withdrawn question go unanswered and only the round
         asked answered, shows a question asked while locked once unlocked, sees a question
         replace a rename dialog without renaming, and snapshots the question.
       - 4g6d. Built: the core's view and commands, starting with the changes not yet sent:
         `host.core` is a watch of a `core-view`, its one field so far `unsent`, the blocks
         whose changes this device could not send (each `unsent-edit`: the block, its name,
         whether the person may edit it again, why it was set aside as a `set-aside` the root
         words, none when access was lost, and the edits that never became a commit), and
         `host.ask-core` takes a `core-command`, so far `restore-unsent` and `discard-unsent`
         (be-wasm-root-host's `Root::show_core`, `take_core_commands`). Whether the list is
         open and which block's discard is being asked are the root's, so they are not in the
         view: be-host's `Unsent(bool)`, `DiscardUnsent`, `ConfirmDiscardUnsent` and
         `CancelDiscardUnsent` become the root's own state, and only the confirmed discard
         crosses. be-host's `--root` runs no block stack, so it shows no unsent changes and
         drops what is asked (`refuse_unserved`, with the lock's and the displays'). 4g7's host
         maps be-host-stack's `UnsentEdit` (its `be_block_client::Aside` rather than words)
         onto it, saturating `kept-edits`. be-sdk-root-testing lists the unsent edits in its
         dialog's place on F7 (`OPENS_UNSENT`, `UNSENT_TITLE`), splitting the view into a memo
         for its area, with Restore and Discard per block; Discard asks first
         (`DISCARD_UNSENT_TITLE`, an alert in the list's place), and a block that leaves the
         list takes its question with it. be-wasm-root-host's
         `a_root_lists_its_hosts_unsent_edits_and_asks_before_discarding_one` restores one,
         cancels and confirms a discard, sees a question whose block left discard nothing,
         and snapshots the list and the question.
       - 4g6e. Built: accounts and adding one (onboarding), as fields of `core-view` and
         cases of `core-command`. The view carries whether the block stack waits for the
         person to open or add an account (be-host's `Screen::Accounts`; 4g6f1 makes it
         `waits-for`'s `account`), the
         `accounts` (each `account-row`: the host's key for it, its name, email, its server or
         none for one kept on this device alone, whether it remembers its organization,
         whether it is open, its `organizations`), `signing-in` (an account being added, with the
         `browser-sign-in`'s page and code once the server gave them) and `account-error`, in
         words as be-host has it. The commands are `open-account` and `choose-organization`
         (be-host's `OpenAccount`, `ChooseOrganization`), `forget-account` (its `LogOut` and
         `ConfirmRemoveAccount`: the root asks first for an account kept on this device alone,
         whose blocks go with it, so be-host's `removing_account` is the root's), `add-account`
         with a `new-account` (`local(name)`, or `server` with its address and the gateway
         token, a `password`: be-host's `SubmitAccount` and its `AccountForm`), and
         `open-sign-in-page` (since 5f5a, the host's `open-page`), `check-sign-in` and
         `cancel-sign-in` (its `OpenLoginBrowser`,
         `CheckLoginNow`, and `RetryAccount` and `CloseAddAccount`, which both drop the sign-in
         and its error). Whether the dialog is open and which step it is on are the root's
         (be-host's `add_account_open`, its generation and the form). The gateway token is a
         secret: be-wasm-ops-bindgen's `secret` option now also makes every type holding one
         derive `Debug` alone, neither copied nor compared, as `Password` is, and `ask-core`'s
         arguments are zeroed once decoded as `unlock`'s are. Reauthenticating an account
         (be-host's `ReauthView`) waits for 4g6f, since it opens over the organizations.
         be-host's `--root` runs no block stack, so it waits for no account. be-sdk-root-testing
         shows the accounts while the stack waits for one (`ONBOARDING_LAYER` on
         `ONBOARDING_SURFACE`, be-root-accounts-ui's `AccountsScreen`, over the app and under its
         dialog, taking every press and, once drawn, the focus, given back when they go), and
         adds an account in its dialog's place (`ADD_ACCOUNT_TITLE`: where to keep it, then the
         server's address and its gateway token, or a name; then `SIGN_IN_TITLE` with the code,
         Check now and Open browser), clearing the token's field as it hands it over, starting
         afresh when it opens, stopping the sign-in when it closes other than for an account
         added, and closing itself once an account it did not list is added; the host's
         question of keeping display settings replaces it without stopping a sign-in, and it
         reopens mid sign-in once the question goes if the sign-in goes on. Removing one kept
         on this device asks first (`FORGET_ACCOUNT_TITLE`). The accounts take back the focus's
         earlier holder from when they took it. At 4g7 be-root-accounts-ui's `AccountsScreen`
         and `ErrorText` move to a crate a root may use (be-host's own UI goes then), rather
         than the root reaching into a crate named for be-host. be-wasm-root-host's
         `a_root_shows_its_hosts_accounts_and_adds_one_handing_over_only_what_was_typed` opens
         an account both ways, asks before removing a local one, hands over a server's address
         and gateway token as typed, opens the sign-in's page, stops the sign-in when closed,
         keeps a sign-in going under the display question and shows it again after, adds a
         local account and sees the dialog close for it stopping nothing, sees the
         accounts go once one is open, and snapshots the accounts, the removal question, the
         dialog and the browser sign-in.
       - 4g6f. Organizations, sessions and their dialogs, in three slices: 4g6f1 what the block
         stack waits for, the organizations and the sessions; 4g6f2 reauthenticating an
         account, the question before discarding unsaved changes (be-host's
         `PendingDestructiveAction`), and the organization's dialogs (inviting, the
         invitations, members and agents, whose links and credentials are secrets the root
         shows); 4g6f3 contacts, share links and leaving a block. Decided for 4g6f2: a secret
         the host hands the person (an invite link made, an agent's credentials) comes back
         once, as the answer to a call of its own (`make-secret`, whose `secret-command`
         names what to make, so the type says which requests wait for a secret), never in
         `core-view`, which carries only
         what is not secret about it (that a link exists, whose, when it expires); the root
         holds it only while the dialog showing it is open, and drops it, zeroed, as it
         closes.
         - 4g6f3. Built: contacts, share links and leaving a block. `core-view` gains
           `contacts` (a `contacts-area`: each `contact-row`, its account, name, email, whether
           verified and its `contact-mismatch`, `older` or `unreadable`; the `contact-card`
           offered by a contact link opened, the one just connected with, busy and error),
           `share-links` (a `share-links-area`: the `share-preview` offered and the one opened,
           each the block's name, its organization, its `share-access` and whether the person
           joins as a guest, all data the root words; busy and error) and `leaving` (the block
           an editor asked to leave, its name and the block it sits in, whether leaving is
           busy and why it was refused: be-host's `LeavingView`, `leave_busy`,
           `leave_refused`). The commands: `open-contact-link` and `open-share-link`, each
           with the pasted link as a `password` (be-host's `OpenContactLink`,
           `OpenShareLink`), `accept-contact`, `accept-share-link`, `forget-contact-link` and
           `forget-share-link` (its `DeclineContact` and `DeclineShareLink`, which also put
           aside what was connected or opened and why it failed, as its `CloseContacts` and
           `CloseShareLinks` did: whether the dialogs are open is the root's, so it starts each
           afresh with them), `remove-contact` (its `ConfirmRemoveContact`; which contact is
           asked about is the root's), and `confirm-leave` and `cancel-leave`. A contact link
           made is `make-secret`'s `contact-link`, answered with `core-secret`'s `link`; the
           contacts' dialog holds itself open while one is being made, as the agents' does, so
           no live link is left unheld. A share preview's name is its maker's untrusted text,
           shown as plain text only.
           be-sdk-root-testing asks before leaving in its dialog's place while the host asks,
           after the discard question and before signing in again (`LEAVE_TITLE`: Leave, which
           stays busy until the host stops asking, or Stay, Escape and closing it, which is
           `cancel-leave`); F12 (`OPENS_CONTACTS`, `CONTACTS_TITLE`) lists the contacts, with
           Remove asked first (`REMOVE_CONTACT_TITLE`), the contact link offered to connect
           with, a contact link to make, shown once, and one to paste; F8 (`OPENS_SHARE_LINKS`,
           `SHARE_LINK_TITLE`) opens a pasted share link, asks before opening what it shares,
           worded as be-host's own dialog words it, and says what it opened. A link opened from
           the page's address (be-host's `open_from_address` on the web) reaches the root with
           4g7, which opens its dialog. be-wasm-root-host's
           `a_root_asks_before_leaving_a_block_and_opens_its_hosts_contact_and_share_links`
           leaves and stays, sees the question stay while leaving and go once left, makes a
           contact link, connects and declines, removes a contact asked first, hands over a
           share link as typed, opens what it shares, and snapshots the leave question, the
           contacts, the contact offered, the share link offered and what it opened.
         - 4g6f2b. Built: the organization's members and agents. `core-view` gains `members`
           (a `members-area`: whether `listed`, each `member-row`, its account, name, email,
           `member-role`, whether it is the person, an agent, or added by the server unsigned;
           busy and error; be-host's `MembersView`, as data the root words) and `agents` (an
           `agents-area`: whether listed, each `agent-row`'s account and name, busy and error).
           The commands: `list-members`, `set-member-role` (a `role-change`),
           `remove-member` (be-host's `ConfirmRemoveMember`: which member is being asked about
           is the root's, so its `RemoveMember` and `CancelRemoveMember` are), `list-agents`
           and `remove-agent`. Making an agent is `make-secret`'s `create-agent`, answered
           with `core-secret`'s `agent`, its `agent-credentials` (name, server, organization,
           and the token and recovery phrase as `password`s): be-host's `AgentsView::created`
           leaves the view. be-sdk-root-testing's F10 (`OPENS_MEMBERS`, `MEMBERS_TITLE`) lists
           the members, each but the person and agents with a change of role and Remove, which
           asks first in the list's place (`REMOVE_MEMBER_TITLE`); F11 (`OPENS_AGENTS`,
           `AGENTS_TITLE`) lists the agents with Remove and a name to make one, the credentials
           answered shown once with Copy and Done, as be-host's own dialog does: the JSON
           bundle a program reads from `BE3_AGENT_CREDENTIALS` (server, organization, recovery
           phrase, token), shown and copied whole. Credentials cannot be had again, so none may
           be lost on either side: be3:root drops a `make-secret` the root cancels before the
           host took it, so the host never makes it, and the agents' dialog neither closes
           (Close, its close button, Escape, the scrim) nor gives way to a question of the
           host's while one is being made, until the answer comes. A question of keeping
           display settings that comes meanwhile waits too, so the host may revert at its
           `revert-at` before the person sees it: the safe way for displays, but the real root
           (4g7) either defers no longer than making an agent can take or lets that question
           go over a dialog held this way. A secret the root no longer
           waits for when the host answers is lost for good: `answer_secret` answers false,
           and 4g7's host then removes the agent it just made and says so in `agents`' error.
           The host refuses `set-member-role` for the person's own role, or one leaving no
           administrator, in `members`' error; the testing root offers no change of the
           person's own role. The secret a dialog shows is now any
           `core-secret` (`Held`, an `Rc` compared by identity), handed by `secret_asker` to
           whichever dialog asks for secrets. be-wasm-root-host's
           `a_root_lists_its_hosts_members_and_agents_and_shows_an_agents_credentials_once`
           changes a role, keeps and removes a member, makes an agent from a typed name and
           shows its credentials, copies them, sees them gone once reopened, sees the dialog
           stay open and a question of the host's wait while one is being made, removes an
           agent,
           and snapshots the members, the removal question, the agents and the credentials.
         - 4g6f2a. Built (4g6f2 split again: 4g6f2b is members and agents): signing in again,
           the question before discarding unsaved changes, and invitations, with the rule for
           secrets the host hands the person. `core-view` gains `reauthenticating` (the account
           whose sign-in ended: its key, name, whether busy and why it failed; be-host's
           `ReauthView`), `discarding` (a `discard-reason`, `switch-organization` or `close`:
           be-host's `PendingDestructiveAction`, as data the root words) and `invitations`, an
           `invitations-area` (whether `listed` since asked, each `invitation-row` as data: its
           id, `invitation-state`, inviter, accepter, the times it was made, opened, expires and
           ended, and whether its link can be had again, never the link; busy and error). The
           commands: `reauthenticate` (its `ReauthSubmit`; its `ReauthLogOut` is
           `forget-account` with the key and its `ReauthClose` is `switch-account`),
           `switch-organization`, `confirm-discard` and `cancel-discard` (its `Discard`,
           `CancelDiscard`), `list-invitations` (its `OpenInvitations`, whose open state is the
           root's) and `revoke-invitation`. Making a link is `make-secret`, a call of its own
           taking a `secret-command` (`invite-member`, `invitation-link`; 4g6f2b adds the
           agent's, 4g6f2b), answered once made with an `option<core-secret>` (`link`, a `password`), or
           nothing if making it failed, why reaching `invitations`' error; `ask-core` answers at
           once, as before. be-wasm-root-host's `Root::take_secret_requests` hands each request
           with the id `Root::answer_secret` answers it by; an id no longer waited for drops the
           secret, and the root is stepped only when one was. be-host's `--root` answers each
           with nothing (`refuse_unserved`). be-sdk-root-testing asks the host's questions in its
           dialog's place while the host asks them, once no dialog is open (the discard before
           the sign-in; the display question still replaces any): `DISCARD_TITLE` (Keep, Escape
           or closing it is `cancel-discard`, the destructive action `confirm-discard`, and one
           the host withdraws closes answering nothing) and `REAUTH_TITLE` (Continue in browser,
           Log out; closing it is `switch-account`, as be-host's is). Signing in again shows as
           the dialog adding an account resumed, which now also closes once a sign-in it showed
           ends with no error. F9 (`OPENS_INVITATIONS`) lists the invitations
           (`INVITATIONS_TITLE`), asking `list-invitations` as it opens: each row worded from
           its data, Link and Revoke while open, New link, asking for one link at a time so an
           answer is the latest request's; a link answered shows in the dialog's place with
           Copy (the host's clipboard) and Done, held as a `Password` behind an `Rc` compared by
           identity, and dropped, zeroed, with Done or the dialog.
           be-wasm-root-host's
           `a_root_asks_its_hosts_questions_and_shows_an_invitations_link_only_once` keeps and
           discards changes, sees a withdrawn question answer nothing, signs in again through
           the sign-in and sees it close stopping nothing, closes the question to switch
           account, lists the invitations, answers New link with a link, sees no second request
           while one waits and a second answer to the same id change nothing, copies it, drops
           it with Done, asks a row's link again and sees a link not made show none, revokes
           one, sees the link gone once reopened, and snapshots
           the discard question, the sign-in question, the invitations and the link.
         - 4g6f1. Built: `core-view`'s `waits-for`, a `core-wait` (`account`, `organization`,
           `session`; none once an organization's blocks are open), in place of 4g6e's flag:
           be-host's `Screen::Accounts`, `Organizations` and `Sessions` (its `Recovery`,
           `Unlock` and `Error` join with 4g6g). `organizations`, an `organizations-area`:
           `listed` (`loading`, `loaded` with each `organization-row`'s id and name, or
           `failed`), the `invitation` opened (`joining`: its organization, inviter, the
           `problem` in words and whether the account may join), and `busy` and `error`.
           `sessions`, a `sessions-area`: whether `loaded`, the organization's sessions of
           every type (each `session-row`: id, name, its `session-type` and whether used
           last), the `session-kinds` a new session can be with their names, the type this
           device opens, and the `profiles`. The commands: `switch-account` (be-host's
           `SwitchAccount` and `ManageAccounts`; logging out of the account open is
           `forget-account` with its key), `reload-organizations`, `open-organization`,
           `choose-session-in` (its `ChooseSession`), `create-organization`,
           `open-invitation` with the pasted link as a `password`, since it is a bearer
           secret (its `OpenInvite`), `join-invited`, `cancel-join`, `choose-session` and
           `close-sessions` (its `SwitchSession`, `CloseSessions`), `open-session`,
           `new-session` (its `OpenNewSession`), `use-profile` and `new-profile`. Showing
           sessions of every type is the root's own choice, so be-host's `EverySessionType`
           and its filtering are the root's: the view lists them all. be-host's `created`
           count, which cleared its form, is the root's too. `core-view`,
           `organizations-area`, `organizations-listed` and `sessions-area` derive `Default`
           (nothing waited for, nothing listed). be-sdk-root-testing's `ONBOARDING_LAYER` on
           `ONBOARDING_SURFACE` (4g6e's accounts' layer, renamed) shows whichever the stack
           waits for, a memo per area off the one view: the accounts, the organizations
           (`ORGANIZATIONS_TITLE`: each with Sessions and Open, Try again when listing failed,
           the invitation with Not now and Join, a name to create one, an invitation link
           handed over as a secret and cleared, though shown as typed so the person sees what
           they pasted, Switch account) or the sessions
           (`SESSIONS_TITLE`: those of this device's type, or every type, each to open, a new
           one, the profiles to use and a new one, Close). be-wasm-root-host's
           `a_root_shows_its_hosts_organizations_and_sessions` clicks each and checks the
           command, the link handed over as typed, the root's every-type choice asking
           nothing, the onboarding gone once nothing waits, and snapshots the organizations,
           the invitation, a failed listing and the sessions.
       - 4g6g. Built: recovery, unlocking and pairing, and the block stack's failure, which
         end 4g6's areas. `core-wait` gains `recovery`, `unlock` and `failure` (be-host's
         `Screen::Recovery`, `Unlock` and `Error`). `core-view` gains `recovery` (a
         `recovery-area`: how many words the phrase has, the `checked` positions the person
         types back, whether it `replacing` one, busy and error; be-host-stack's
         `RecoveryView`, without its words), `unlock` (an `unlock-area`: the account's name,
         whether a pairing code is out, error; its `UnlockView`, without the code), `pairing`
         (each `pairing-request` another device made: its id, device name and why approving
         was refused; be-host's `PairingRow`) and `failure` (a `core-failure`: the message and
         the changes not saved; its `ErrorView`, whose pending action is the root's). The
         phrase's words and a pairing code are secrets the host hands the person, so they come
         from `make-secret` (`recovery-phrase`, which the host keeps until confirmed, so it may
         be had again, and `pairing-code`), answered with `core-secret`'s `phrase` and `code`;
         what the person types crosses as a `password` inside a command:
         `confirm-recovery` (the checked words, in order, separated by spaces; be-host's
         `ConfirmRecovery`), `unlock-with-phrase` and `approve-pairing` (a `pairing-approval`,
         the request's id and the code its device shows). The rest: `new-recovery-phrase`,
         `cancel-recovery`, `cancel-pairing`, and after a failure `restart`,
         `delete-client-database` (be-host's `ConfirmErrorAction`; its `AskErrorAction` and
         `CancelErrorAction` are the root's) and `exit`. be-host's `--root` waits for none of
         them. be-sdk-root-testing's onboarding shows the recovery phrase (`RECOVERY_TITLE`:
         asked for as it shows, numbered, held only while it shows; a field for the checked
         words; Confirm, New phrase, and Keep the old one while replacing), unlocking
         (`UNLOCK_TITLE`: the phrase to type, Unlock, Pair with another device, whose code shows
         with Cancel) and the failure (`FAILURE_TITLE`: Restart, Quit, and Delete local copy,
         asked first with the changes it loses). Secrets the onboarding asks for reach it as
         the dialogs' do, through `secret_asker`, held by its own `Closing`. Another device's
         request is a question of the host's (`PAIRING_TITLE`), after leaving a block: the code
         typed approves it, and Not now puts it aside, the root asking about it no more.
         be-wasm-root-host's
         `a_root_shows_its_hosts_recovery_phrase_and_unlocks_and_pairs_handing_over_only_what_was_typed`
         answers the phrase asked for, hands over the checked words, the phrase and a pairing
         approval's code as typed, shows a pairing code answered, restarts, quits and asks
         before deleting, puts a request aside, and snapshots the phrase, unlocking, the code,
         the failure, its question and the pairing request.
       - 4g6a. Built: the lock screen, over the screen lock and password check the host grants.
         The lock is the host's (the platform's, a login session's): `be3:root` carries it as
         data, nothing beui's. `host.lock` is a watch, as `host.notices` is, answering the lock
         (`lock-state`: whether the host can lock, whether it is locked, whether a password is
         being checked, why the last was refused, whose session it is, the power actions the
         lock screen offers, and `retry-at`, the frame clock's time the host's wait after failed
         checks ends at, which the root counts down itself; until the host shows the lock again
         with none, once the wait is over, a password is dropped unchecked) once it changes; `host.lock-session` asks the
         host to lock it; `host.lock-power` is a power action chosen on it; and `host.unlock`
         hands the host what the person typed, answering nothing: how the check went reaches
         the root only through `lock`. The host takes one password at a time: while one is
         handed over and not taken, being checked, or while the lock has a `retry-at`, or while
         the session is not locked, `be3:root` drops one unchecked. 4g7's host shows the lock
         again with no `retry-at` when its wait expires. The host rate-limits failed
         checks with a growing wait, as the login session's lock does (`login_session::lock`'s
         `FREE_ATTEMPTS` and penalty), which is the guard against guessing, since a root can
         always lock the session itself. The password is be-wasm-password's `Password`, the one
         type be3:root's `password`, the login session's lock and PAM share: zeroed when
         dropped and never printed, so the generated call's `Debug` shows nothing of it. What
         holds of the secret: the host zeroes its decoded copy once checked and nothing of it
         crosses back; be-wasm-ops zeroes the arguments of an accepted call taking a
         secret once decoded (be-wasm-ops-bindgen's `secret` option, `be_wasm_ops::scrub`; no
         other call pays for it) and the root host each frame it received; the guest's own
         buffers (its text field and what encoded the call) and, on the web, the page's copy
         are not scrubbed, so a root clears its field as it hands it over and keeps no copy
         (be-wasm-root-host's `Root::show_lock`, `take_lock_asked`, `take_unlock`,
         `take_lock_powers`). be-host's `--root` serves the login session's lock
         (`login_session`'s `ScreenLock`, PAM) since 4g7g1. be-sdk-root-testing shows a lock screen while locked (`LOCK_LAYER`, beui on
         `LOCK_SURFACE`, hit everywhere, capturing and focusing): over everything, toasts
         hidden, taking the focus for its password field once drawn and giving it back once
         unlocked, the root intercepting none of its own keys meanwhile, only the F5 test
         fixture, and opening no dialog;
         F4 (`LOCKS_SESSION`) asks the host to lock, and F5 (`UNLOCKS_TWICE`), a fixture,
         hands over a stray password twice as a root gone wrong might. be-wasm-root-host's
         `a_root_shows_its_hosts_lock_screen_and_hands_over_only_what_was_typed` checks a
         password dropped while unlocked, while one is checked and while the host makes the
         person wait, the toasts hidden, a press over the app landing on the lock screen, the
         input method on its field, the password handed over as typed and the field cleared,
         the countdown (snapshotted with the refusal), and the focus back in the dialog's field
         once unlocked.
         Left for later in 4g6: onboarding, saving, keep changes, organization and
         be-root-accounts-ui, which need the block stack's messages through `be3:root`; the
         recovery phrase (`UnlockWithPhrase`), which crosses as a password does (all since
         built: 4g6b to 4g6g, and 4g5's memory graph).
     - 4g7. The compositor itself: app views (each declaring its layer's hit and gesture
       areas and placer), anchored views placed outside groups (The layer list, Built
       (step 4b)), editors, desktop windows, the camera and the palette, the chords along the
       focus (Tab and F6 between surfaces, the palette's), and drive's commands split as The
       root guest says. Then be-host brings back under `--root` what the host keeps, and the
       root becomes the default. A real root shows a lock layer per window or display,
       each the size of it, as be-host's lock screen does per display today.
       The slices, agreed. The compositor is about 7,000
       lines of `src/compositor` (app views 2,200, editors and the camera 2,400, desktop
       windows 1,200, anchored views 500, the palette 500), over be-host-runtime's
       orchestration; each slice moves one area and its tests, and be-host keeps running its
       own until the last.
       - 4g7a. The real root's crate (decisions/the_real_root_is_its_own_crate_not_the_testing_root.md). be-sdk-root-testing is a test fixture and stays one:
         its keys (F2 to F12) and its fixed 152-point dialog exist for tests. The real root is
         a new guest crate (`crates/be-root`, a cdylib on be-sdk-root and be-sdk-beui-root),
         which be-host's `--root` runs when it is given no other, and which starts with what
         4g6 built in the test root, moved rather than copied: the lock screen, notices and
         the slow save's toast, keep changes, the core's areas and their dialogs, and the
         statistics panel, worded and laid out as be-host's own UI (its `src/ui`), on
         be-host-accounts-ui moved into a crate a root may use. be-sdk-root-testing keeps
         only what its own tests check (a dialog, the lock, a notice, the statistics), each a
         fixture of its own rather than the product's, and
         be-wasm-root-host's area tests move to the real root's crate, run on the same host.
         In two parts:
         - 4g7a1 (built). `crates/be-root`, a family of its own (`be-root-*` in
           buck/cargo/layers.bzl, which may use be-sdk, beui, be-lib and be-wasm, and which
           be-host may use), holds 4g6's pieces moved from be-sdk-root-testing as they were:
           its notices, the slow save's toast, the lock screen, keep changes, the core's
           onboarding, areas and dialogs, and the statistics panel with its memory graph.
           Its F-keys are gone: a menu at the window's top right (`MENU_LAYER`, beui's
           `MenuButton` on `MENU_SURFACE`, shown while nothing waits, over the statistics
           panel and under the dialog, hit only at its button, `MENU_BUTTON`, and where the
           menu it opens shows) opens what be-host's organization menu does: unsent edits,
           contacts, a share link, invitations, members, agents, sessions, switching
           organization or account, a new recovery phrase, locking the session, and the
           statistics. Its guest is split by area (`guest/onboarding.rs`, `dialogs.rs`,
           `lock.rs`, `notices.rs`, `statistics.rs`, `menu.rs`). be-host-accounts-ui is
           be-root-accounts-ui. be-sdk-root-testing is back to its fixture of before 4g6b
           (the triangle, the strip, the rename dialog, toasts, F2 to F5), with nothing of
           the product's in it: its lock screen is a password field, the host's refusal and
           the power buttons, and its statistics panel the rows as lines of text, no graph;
           the lock card and the memory graph are be-root's alone, their paintings moved
           with them. be-wasm-root-host's area tests run be-root in its own crate
           (`BE_ROOT_WASM`), their dialogs opened from the menu. be-host's `:native` stages be-root, and `--root`
           alone runs it (`be_root_in_place_of_the_hosts_ui_shows_its_onboarding`).
         - 4g7a2 (built). be-host's wording and layout. `frame-request` carries the host's
           window (`window`: its size in points and pixels per point) and time zone
           (`utc-offset`); be-root fills the window with every surface but the statistics
           panel (`STATISTICS_WIDTH` at its right edge) and resizes them as it changes, the
           fixture's `SIZE`, `DIALOG_SIZE`, `MENU_AREA` and the scrim layer gone. Its dialogs
           are be-host's own, beui's `DialogFrame` at be-host's width and kind for each
           (`Presented`) on a surface the window's size, whose scrim Escape and a press
           dismiss (the question of keeping display settings reverting, as be-host's does,
           and a dialog waiting for a secret that cannot be had again holding); every
           dialog's own Escape handler that only closed it is gone. Its titles, copy,
           labels and layouts are be-host's: the dialogs, the onboarding (the account card
           and menu, opening, joining and creating an organization, the settings profile and
           sessions, the recovery phrase checked a word a field, unlocking with the phrase or
           another device, the failure with Copy and Delete client database), adding an
           account (where to keep it, the build's default server first), and the lock screen
           with its clock at the host's offset. Its menu shows be-host's organization menu:
           how changes sync, unsent edits while there are some, the escrow warning, Stop
           hosting each kept block, Invite member for a company, Members and Invitations for
           an administrator, and Manage accounts naming who is signed in; Lock, which
           be-host's menu has not, is gone. `core-view` gained what that needs
           (`organization`, `company`, `administrator`, `escrow-warning`, the host's own
           reason, `hosting`, `default-server`; who is signed in is the current account) and
           `core-command` `stop-hosting`; be-host fills them since 4g7b2a. An agent's credentials
           cross as the bundles the host's block stack encodes (`agent-credentials`'
           `bundle`, `proxy-bundle` and `proxy-header`), which the root only shows and copies. Left to be-host until it hands them over (4g7g): About, Close be-host,
           its other debug panels and the inspector in the menu; the invite's QR code and
           Share; Invite member inside Members; and the web's note that a local account
           lives only in the browser.
       - 4g7b. App views: be-host-runtime's orchestration (pacing, settle, restarts, grafting
         the accessibility trees) as a guest library the root links, and `app_view`'s views
         in the root, each declaring its layer's hit and gesture areas and placer. Until step 5
         the host serves the editors of the apps the root embeds, through the root
         (decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md); step 5
         deletes the host's end (be-host-runtime's `Forwarded`, the `be3:root` calls below and
         `Wire`'s forwarding).
         - 4g7b1 (built). Serving through the root. `be3:root`'s `host` gained:
           - `editor-of(block)`: the staged app and entry point that edit it;
           - `open-editor(instance, block)`: the host opens the block's editor in the app the
             root spawned as that sandbox instance, which must run the app `editor-of` names
             (be-wasm-sandbox-host's `Server::app_of`). It answers with the editor's instance
             and the frames that open it;
           - `forward(instance, frames)` and `forwarded()`: be-wasm-ops frames, each as
             encoded, carrying what the app sends on the editor's ops and on those it starts
             under them, and what the host answers.

           The host's end is be-host-runtime's `Forwarded`: a `Wire` on a relayed connection,
           whose ops carry be-wasm-ops' `RELAYED_BIT`, and `Instances` with the app's
           manifest's rules. `Instances` takes the editor in with `open_forwarded`, and serves
           it each pass with no screen of the host's. The root's `Wire` routes by op id alone:
           - `take_forwarded` holds every frame on a relayed op or on an op the app started
             under one;
           - `relay_forwarded` sends the host's frames unread.

           be-sdk-root's `Embedded::spawn_block` spawns the app, has the host open the editor,
           relays the opening once the app says hello, and hears the host for every app it
           opened that way. Tests:
           - be-sdk-app-host's `an_editor_a_roots_host_opened_is_served_by_the_host_through_the_root`;
           - be-host-runtime's `a_blocks_editor_a_root_embeds_is_sent_its_content_through_the_root`,
             in which a counter block's snapshot reaches an app through a root's wire.

           be-host under `--root` runs no block stack yet, so it answers `editor-of` and
           `open-editor` with why. Left for later:
           - the host's `Answer`s to editor calls (`commit-creation`, `render-clip`) on the
             relayed wire;
           - closing an editor short of the app stopping.
         - 4g7b2a (built). be-host runs its core under `--root`. `RootShell` owns `HostCore`
           and steps it each frame, before the root's frame:
           - the data directory and its lock;
           - the block stack, accounts and session;
           - the dev workspace, since `--root` and `--dev-workspace` now go together.

           The core opens no editor of its own here. It keeps the session's block
           (`HostCore::ensure_session`) for the root to show. It fills `core-view`, does its
           commands and answers its secrets (`root/block_stack.rs`), which takes 4g7g's
           block-stack part.

           It serves the root's editors (`serve_editors`):
           - `editor-of` names the session's own editor for the session's block, else the
             registry's default for the block's type (`EditorRegistry::editor_app`);
           - `open-editor` opens it in a `Forwarded` for the root's instance, once that
             instance runs the app.

           Host test: `be_root_in_place_of_the_hosts_ui_shows_its_signed_in_block_stack`.
           be-host's `root::block_stack` tests make agents for the root on a harness server:
           one asked for while another is made waits and gets its own credentials, and one the
           root stopped waiting for is removed. An editor whose frames break the protocol is
           stopped toward the root: be-wasm-sandbox-host's
           `an_instance_its_host_fails_stops_and_says_why` and be-wasm-root-host's
           `an_app_its_host_stops_stops_toward_the_root_which_draws_on`.
         - 4g7b2b (built). The session's view, in be-root (`guest/session.rs`):
           - `core-view`'s `showing`, the session's block, is shown through
             `Embedded::spawn_block`, filling the window under the root's own UI and following
             it (`Embedded::show`);
           - a notice over it shows the app loading, or why it stopped or could not start, in
             be-host's own words; Reload starts an app that stopped again;
           - `editor-app` carries the app's name for those words.

           The root's `paintings` carry each embedded app's screen as the app painted it
           (`Embedded::paintings`), under the id of the layer showing it, and `drive paint`
           places them. be-root test:
           `a_root_shows_why_the_block_its_session_shows_cannot_be_opened`. The host test
           above paints the workspace app's frame.

           Left for later:
           - building `core-view` only when the stack or one of the core's areas changed
             (`stack_changes`, the areas' own state), rather than each frame, and comparing it
             with the last view handed (`root/block_stack.rs`'s `view`).
         - 4g7b3. Children: their placements, focus, the keyboard and drags, through
           the root's layers. Desktop windows stay with 4g7e. In parts:
           - 4g7b3a (built). Block children placed. be-sdk-root's `Embedded` keeps the
             children each view placed (`Embedded::placed`), those that come or go with the
             present that draws their holes (be-sdk-app-host's holds), owing the root a frame
             until it reads them, and `Children` shows them: each block child placed to run its
             editor (passive, active, live or in place) is the block's editor in an app of its
             own (`Embedded::spawn_block`, whose `editor-of` and `open-editor` now take a
             `shown-block`: the block with the editor and view block its placement names), asked
             for one screen (`CHILD_SCREEN`) the size of its place at its placer's raster, in a
             frame of its own when placed with one. Its layer goes under its placer's, or over
             it for `ChildLayer::Above`, clipped to what shows of it, and the placer is hit
             everywhere but where a child that takes input is (be-lib-geometry's
             `Rect::subtract`, moved from be-host-runtime's `pieces`); a passive child is hit
             nowhere. Their own children are shown the same way, and a block open above is
             refused in be-host's words. `be3:root`'s `host.show-children` tells the host how
             each view's children are (ids only: the editor showing each, whether it takes
             input, why it shows nothing); be-host's `child_status` makes each child's status
             from the manifest of the app it opened there, and `Forwarded::show_children`
             tells the placer (`Instances::set_forwarded_statuses`). be-root's session shows
             its editor's children, waits for those still opening before it settles, and
             paints their screens. Tests: be-sdk-root's `children::tests`; host test
             `be_root_in_place_of_the_hosts_ui_shows_the_children_its_session_places`. Left for
             later: a block's revision error (`be_host_stack::revisions::error`) reaches the
             placer's status only when the root shows its children again, not as the revision
             changes.
           - 4g7b3b (built). The keyboard. `Children` reads each editor's highest
             `keyboard-ask` from the placements it settles (`hear_asks`); one above every serial
             acted on for that editor is a new ask, and `Children::keyboard`, after the frame's
             layers are drawn, moves the keyboard into the child's layer if its app runs and its
             layer is drawn, or else out of the placer's own screen (`KeyboardMove::Out`), for
             the child to take once it shows while nothing else took it; only ever from within
             the editor's views and the children they show, and with no keys held
             (decisions/keys_are_never_held.md). be-root's session applies it before its own
             dialog, lock screen or accounts take the focus (`keyboard_into_children`). Each
             placer above the child the keyboard goes into, pressed or moved there, hears
             `child-focused` (be-root's `follow_focus`, `Children::focused_into`, `be3:root`'s
             `host.tell-placer`, `Forwarded::tell_placer`). A press anywhere but in an active
             child, or Escape in its placer's view, takes it back (`Routed::pressed`,
             `Children::revoke`), and its placer hears it is no longer active. An Escape that
             reaches the active child and that it does not handle takes nothing back: the
             keyboard stays in the child (the user's decision; decisions/keys_are_never_held.md),
             and nothing in the root passes an unhandled key on to the placer. `Forwarded`
             answers what an editor tells the shell and refuses what it asks (the root's views
             take none of it yet). Tests: be-sdk-root's `children::tests` and `tests`; host test
             `be_root_in_place_of_the_hosts_ui_hands_a_childs_keys_to_it`. Left for later: an
             ask acted on only while no popover or keyboard-taking layer of the editor's is
             open (they are inside its screen, so the root sees none), and the press that
             promotes a child replayed in it.
           - 4g7b3c (built). A child that takes its placer's frame, and docks that join across
             apps. An active or live child placed without a frame of its own in its editor's
             content view, when that view has a frame and the child shows its screen
             (`framing`, `content_view`), is asked for its placer's screen with the placer's
             frame drawn and its placed rect as the frame's `content` (`framing_screen`), shown
             over the placer, which is asked for its view with no chrome meanwhile
             (`Children::withdraw_chrome`, the outermost placer's too); it is hit but where its
             content shows outside its place (`framing_hit`, from the frame reports `Embedded`
             now keeps), and a press there or Escape in the placer takes the frame back from
             every child of that view that could take it (`frame_revoked`), as be-host's
             `revoke_frame_child` does. The outermost `Children` holds one be-sdk-app-host `Docks`:
             each editor registered with its block and app, what each placer places in dock tab
             bodies and the child taking its frame (`docked_children`, `Docks::placed`), what
             each app's docks said (`Embedded::take_docks`, from its layout commits and the
             presents that release them), and what the docks have for each editor handed to
             the host through `be3:root`'s new `host.dock` (the app protocol's
             `list<dock-update>`, encoded), which `Forwarded::dock` answers the editor's
             dock watch with. A docked child is asked for its frame `docked` and stays open,
             unplaced, while its dock is joined; the bodies of a joined dock's tabs and bars
             (`ChildContent::DockTab`, resolved through `Docks::resolve`) are each another
             screen of the owning editor's app, its view placed `Dock` and framed where it holds
             the content, shown where the outermost dock places it, with the owner's children
             in it, and an ask for the keyboard lands in the view holding the content. Tests:
             be-sdk-root's `children::tests` (a frame taken over has no painting: be-host's UI
             makes no child that takes a frame and shows under the root, since a canvas
             previews a card until focused and the root shows no previews yet); host test
             `be_root_in_place_of_the_hosts_ui_shows_a_joined_dock`, which makes a beui demo
             under be-host's own UI and restarts under the root (`HostTest::restart_as_root`),
             since nothing opens a block from the root's views yet; for it be-host asks its
             stack to list the blocks the root asks editors of (`Owner::Root`) and waits for
             that listing, where it refused any not listed yet once started on kept data.
           - 4g7b3d (built). Previews, opening blocks from the root's editors, and names:
             - A child placed as a preview runs its editor (`runs_editor`), asked for its
               preview view (`PREVIEW_SCREEN`, `preview_screen`, capped at 2048 pixels as
               be-host's `preview_scale` caps it). `be3:root`'s `shown-child` says how
               (`shown-preview`: `view`, or `label` for an editor whose manifest names no
               preview view, which `editor-app.preview` tells the root before it spawns
               anything). Since the thumbnails work it is a picture, not a
               layer: `shown-child.picture` names it and the host offers the placer's app a copy
               of the surface (guides/apps/children.md, Under a root), or a block's kept
               thumbnail. Promoted (a canvas focusing its card), the child keeps its editor,
               asked for its main view.
             - Opening a block: under `--root` `HostCore::instance_heard` keeps the
               `open-block`s of the root's editors (`root_opens`), and be-host's `open_blocks`
               hands each to the nearest of the asking editor and those placing it (which
               `host.show-children` names) whose manifest accepts show requests, else the editor
               showing the session's block, as be-host-blocks' `placing::handler` does
               (`Forwarded::show_block`).
             - Names: an app reads block types' display names and icons from its
               `block-types-watch`, which it opens on its own connection, so under a root the
               root's wire answered it and nothing fed it: `be3:root`'s new
               `host.block-types` hands the root the host's catalog (with the programs'
               editors), which be-sdk-root tells every app it runs (`tell_types`). Names read
               "Untitled" only where a block had no name of its own.

             A child placed in a preview view is a preview too (`in_view`), as be-host-runtime
             makes it, and an editor shown only as a preview has no dock: be-host keeps previews
             out of its docks, and the root's `Docks` looped between it and the docked editor of
             the same block (a slide in the filmstrip and on the stage).

             - The camera of a placed child: a child placed by its parent without a frame of
               its own (a card, or one taking its placer's frame) keeps no camera, as under
               be-host, so `be3:root`'s new `host.place-content` tells the host where its content
               shows in its main view (`placed_content`: the whole view, or its placed rect while
               it takes the frame) and the size it wants, which the root hears from the editor's
               own `tell` (`Embedded::intrinsic`); be-host hands a pan-and-zoom editor that rect at
               its scale over that size (`view-changed`, `Forwarded::set_view`), as its `Camera`
               does, so the world stays where the card was. Superseded since: the root works the
               view out itself and asks for the child's screens with it
               (`screen-request.view-frame`, the frame-taking child's entry below), and
               `host.place-content` and `view-changed` are gone.

             Tests: be-sdk-root's `children::tests`; host tests
             `be_root_in_place_of_the_hosts_ui_shows_a_presentations_slides_as_previews`,
             `..._hands_a_canvas_frame_to_the_editor_on_it` (the frame-takeover painting, a pan
             and zoom editor on a canvas) and `..._opens_a_block_its_files_open`. An embedded
             app asked for no screens (a child shown as its label) is asked for no frame and owes
             the root none (`Embedded::draws`): it presents nothing, so a frame asked of it waited
             out the root's stopped-clock budget. A preview's camera, fitted to its stage, had no
             scale before the stage was measured: beui's `Canvas` took that first scale (f32's
             epsilon) as its text raster at once and the next only after its settle, so a glyph
             drawn meanwhile was a quad millions of points across, and a preview whose repaint
             its `Cooldown` held showed it (`..._shows_a_presentations_slides_as_previews`
             without a pause, 4 runs in 15). The canvas is handed no view until its stage is
             measured, and a `Canvas` with no view keeps no raster. Left for later:
             - a search hit's place handed to the block it opens (be-host's `reveals`);
             - each preview is an app of its own rather than drawn once at its largest (built
               with 4g7b3e).
           - 4g7b3e. A block in several places sharing one editor (one app per staged app
             rather than per child, a twin for a placement naming another editor, and a block
             previewed in several places drawn once, at the largest, each place showing its
             part), occluders, `fit`, and a child in place at its zoom, rotation and opacity.
             - Built: a child's layer is placed through its placer's (`placed_transform`): at
               its place, turned by its `rotation` about its middle, faded by its `opacity`,
               and, placed with an intrinsic size by a placer whose editor does not pan and
               zoom (`editor-app.pan-and-zoom`, `placed_zoom`), laid out at its place's size
               over the zoom that fits that size and drawn at that zoom, its editor told the
               size by `be3:root`'s new `host.assign-size` (`Forwarded::resized`, be-host's
               `resized`). A child placed to `fit` is asked for at most that room
               (`ScreenRequest::fit`) and its placer hears what it took
               (`shown-child.intrinsic`). Occluders give the placer the presses over the
               children placed before them (`occluders_of`, `placer_hit`, `without`). Tests:
               be-sdk-root's `children::tests`; host test
               `be_root_in_place_of_the_hosts_ui_shows_a_checklist_in_place_on_a_canvas`. No
               app reaches a zoom other than 1, a rotation or an opacity under the root yet:
               its top-level canvas has no camera until 4g7d, no editor's manifest allows
               rotation, and a canvas offers no opacity for an editor card; an occluder over a
               child placed above its placer hides it from presses but not from sight; the hole
               a turned child takes the presses of is the upright bounds of its place, not its
               turned shape. Each hole keeps the occluders of its own child: the placer is hit
               unless a hole is there and none of its occluders is, as be-host-runtime's holes
               say. A child placed to fit takes the presses of the room it took.
             - Built: each staged app runs once for every child the root shows, in be-sdk-root's
               `Pool` (`Embedded::spawn_app`, `open_editor`, `show_editor`), each editor asked
               for screens numbered from its instance (`main_screen`, `preview_screen_of`) and
               closed in it once no place shows it (`be3:root`'s new `host.close-editor`,
               `Forwarded::close`); the app stops once it holds no editor. A block placed in
               several places shares one editor (`EditorKey`), at every level, unless a place
               asks for another editor than the one holding the block (a twin, `editor_key`);
               previews never are. Places say what they ask as the settle visits them
               (`PlaceAsk`), and once every place did, each editor is asked for its screens
               (`Editor::show`): its main view at one place, the one placed active, else the one
               that showed it, else the first; its preview view at the largest preview, as
               be-host's `apply_offers` draws it; every other place shows a copy of that screen
               (`copy_layer`), scaled to its place, hit nowhere and without the editor's own
               children, which the first place the settle visits follows for it (`owns`). Tests:
               be-sdk-root's `children::tests`
               (`a_block_placed_in_several_places_shares_one_editor_but_a_twin`); host test
               `be_root_in_place_of_the_hosts_ui_shows_a_block_placed_twice_with_one_editor`.
               An editor's own children are followed against the screens it was asked for at
               the settle before: one whose screens changed lays out anew, and that layout's
               placements bring the settle that follows them (walking the children again at
               once kept the root owing frames). While the place showing an editor's main view
               takes its placer's frame, no other place shows a copy of that frame-sized screen.
               A place naming the editor that holds its block shares it, as be-host compares
               the editor the block is open in (`editor-app.editor`). Left for later: the app
               showing the session's block is not shared with its children (its screen is the
               root's window's); a copy shows the whole of the screen, not the part each place
               shows as be-host's shown parts say; the editors' lifetimes (one of two places
               going, the last going, an app failing) have no test with a fake app, which
               be-sdk-root has none of yet; the bodies of
               joined docks whose paths lead through a shared editor reach its own children only
               from the place that follows them.
           - 4g7b3f. Drags out of and into children (`drag-block`, `drag-accepted`), and a
             joined dock's tab menus, picks and details with the rest of the editors' shell
             messages the host's `Forwarded` refuses or drops today (`menu`, `details`,
             `child-menu-pick`, `leave-frame`); the docks' `take_picks` and `take_details` in
             `Children::hear_docks` are dropped until then. `intrinsic-size` is the root's
             already (`Embedded::hear_tell`, handed on with `host.place-content`): an editor's
             `tell` is not under its relayed op, so the root answers it and the host never sees
             it, and routing it to the host as well would read it twice.
             - Built: `be3:root`'s `host.tell-placer` became `host.tell-editor`, which carries an
               encoded `EditorEvent` (`child-focused`, `child-details`, `menu-pick`, `drag`; the
               host's `Forwarded::tell` drops any other). `Embedded::hear_tell` keeps what the
               root acts on (`take_told`): menus go to the root's `Docks` (`set_menu`) and, for a
               child taking its placer's frame, to its status as the menu of the editor drawing
               that frame (`chrome_owner`, `shown-child.menu`), as be-host's `frame_menu`; an
               ask for details goes to the docks (whose `take_details` and `take_picks` reach
               the editors they name), else to the child's placer
               (`child-details`); a pick from a child's menu goes to the editor drawing its
               frame (`menu-pick`); `leave-frame` gives the frame back as Escape does. A block
               an editor drags (`drag-block`) is lifted as soon as the root hears it (the app
               owes a frame for it): be-lib-input-router's `start_drag` on the layer of that
               app holding the press (`Windows::start_drag`), whose press ends cancelled. The
               router carries it; `Embedding` takes what it did over each layer
               (`Windows::take_dragged`) to the view there that takes a drag (`drop_site`: the
               main view, or a dock view framed for the content), keyed by view, with the
               modifiers the router holds saying what a drop does; a release drops it, and
               Escape puts it down (the router's, as beui's board cancels). An editor that
               takes it (`drag-accepted`) shows the alias cursor, the root owing a frame once
               that changes. A child's status now names the block it shows
               (`shown-child.shows`), so the host words it from the editor that will show it
               while that opens, as be-host does (a canvas keeps a new card only if its editor
               resizes both ways), and carries the size its editor's content wants
               (`shown-child.intrinsic`). Host test
               `be_root_in_place_of_the_hosts_ui_lands_a_block_dragged_from_the_files_on_a_canvas`;
               the root paintings with a tab now show the tab's child's menu in its bar.
               A card dropped under the root is fitted to its child's intrinsic size as under
               be-host (the checklist declares one, and be-host tells no default size before
               the child's editor has drawn). A pick from a joined dock's tab
               menu (the docks' `take_picks`, sent as `menu-pick`) and a docked child's details
               (`take_details`, as `child-details`) reach their editors as under be-host: host
               tests `be_root_in_place_of_the_hosts_ui_picks_from_a_joined_canvas_tab_menu`
               and `be_root_in_place_of_the_hosts_ui_opens_a_joined_blocks_details_from_its_tab`.
               Files dragged in from outside the window: be-host's `RootShell` takes them
               (beui's `Program::file_drag`) and hands them on in order with the window's input
               (`input.drag-files`: hovered, cancelled, or dropped with what each file holds, read
               by the host), and `Embedding::drag_files` carries them to the view under the
               pointer that takes a drag (`drop_site`) as it carries a block: there with no files
               while they hover, with the files once dropped (a `Files` clip, as a copy). A view
               a dock shows an editor's content in (a tab's body) hears them as its main view
               would, under be-host too (be-sdk's `EditorHost::files`, which looked only in the
               main view, so a canvas in a workspace never took a dropped image). No pointer
               moves come while the system carries files, so the platforms say where they are as
               the pointer's (beui-platform-winit from `DragEntered` and `DragPosition`, the web
               from `dragover` and `drop`), which be-host's own views read too, and the root finds
               what is under the pointer as the files arrive and as they drop
               (`Embedding::files_at_pointer`). A drop of nothing that could be read (a folder)
               ends the drag where it is. Host test
               `be_root_in_place_of_the_hosts_ui_lands_a_file_dropped_from_outside_on_a_canvas`.
               - Left: a `FileDrag` names no window, so files dropped on a window of the root's
                 other than its main one do not land; the files are read whole on the frame's
                 thread and copied through the root's memory, with no cap on their size; and a
                 drop on a view other than the one an editor shows (a tab's body) is placed by
                 that one's scale, as a block dragged there is (be-sdk's `editor_state`).
               - Left: a pick through a child's menu that its placer shows (`child-menu-pick`)
                 has no host test, and no editor found shows one: a pan and zoom editor, a text
                 and a checklist on a canvas each leave the canvas's tab menu as it was when they
                 take the keyboard.
           - 4g7b3g. The other kinds of child: web views, host panels, pickers, creations,
             artifact settings and rename forms, which the placer hears are unavailable until
             then. A web view stays as under be-host until real web views exist: its editor's
             `web-view-new` reaches be-host (the root forwards it), which answers it failed
             (`drive_web_views`), and the editor shows that message in the child's place
             (be-app-browser-tab's `a_refused_web_view_shows_why_in_its_place`); no host has a
             web view backend.
             - Built: dialogs, a picker, a rename form and an Export dialog. `be3:root`'s
               `editor-of` and `open-editor` take a `shown` (a block, or a dialog as its
               encoded `ChildContent`); be-host opens a dialog in the editor that runs it, as
               its registry chooses it (`accepting(Pick)`, `accepting(Rename)`, `exporting`),
               in its role (`InstanceRole::Picker`, `Rename`, `Export`, with `ask_picker` and
               `ask_export`). A dialog, like every place, has an editor of its own, and names
               no block. What it tells the shell that its placer's status says (`picked`,
               `close-dialog`, `handles-dismiss`, `show-card`) the root relays to the host
               (`host.tell-shell`, `Forwarded::shell_told`), which words the status from it
               (`picked`, `dialog`, `card`), again for every view the root showed once one
               tells it something. Test: be-sdk-root's
               `a_dialog_child_runs_in_an_editor_of_its_own`, and since 4g7c the host test
               `be_root_in_place_of_the_hosts_ui_shows_a_picker_a_canvas_places`. An Export
               dialog's height (be-host's `view_size` of it) is not reported yet; a dialog no
               app runs is worded as a block's.
             - 4g7b3h. Built: a dialog placed in a view anchored to an edge of its owner's (a
               phone's sheet) opens as a sheet, laid out for touch, as be-host opens it
               (`be3:root`'s `shown.dialog` is now a `shown-dialog` with `sheet`, which the
               host hands on as `PickerRequest.sheet` and `InstanceRole::Rename`'s sheet). An
               Escape an active child leaves to its placer no longer takes it back: the
               keyboard stays where it is (the user's decision); a press outside still does,
               and Escape in its placer still takes a frame back. A web view is its editor's
               own: the host's `Forwarded` fails it as be-host-runtime does
               (`drive_web_views`), so its editor says why in its place, and the root says
               nothing of the child, as be-host. A browser tab's page showed nothing under
               either: its address bar, joined to the workspace's dock as a band, measured
               4096 points tall (be-sdk-beui's `MeasuredBar` laid it out in a 4096 point
               room, which its band surface's scroll filled across), so the band covered the
               page. It now measures the bar at its natural size. Host tests
               `be_root_in_place_of_the_hosts_ui_opens_a_picker_as_a_sheet_on_a_phone`,
               `a_web_browser_tab_says_why_it_shows_no_page` and
               `be_root_in_place_of_the_hosts_ui_says_why_a_web_browser_tab_shows_no_page`.
             - 4g7b3k. Built: creations. A creation child (`ChildContent::Creation`) is a
               dialog the root opens like a picker: the host opens the template's editor in
               it (`EditorRegistry::creation_app`, `InstanceRole::Creation`) and steps it
               through the one `step_creation` be-host's compositor steps its own with
               (editors.rs: the "Your files are still loading" policy, parent and name, the
               "could not be created" wording). Its placer's `commit-child` reaches the root
               (`Embedded::hear_tell`), which hands it to the host under the child's editor
               once that opened (`Children::relay_commits`, `host.tell-shell`; dropped once
               the child failed); once the editor is open (a dialog's accepted), the host asks
               it to make the block (`Forwarded::commit_creation`), whose answer reaches the
               creation's `Inbox` as be-host's `AppCreation` hears it (`InstanceEvent::Created`).
               A failure is not final in either host: the placer committing again tries anew.
               A creation whose editor fails says it could not be created, as be-host does.
               Host test `be_root_in_place_of_the_hosts_ui_makes_a_block_a_picker_creates`.
               Under the root `Forwarded` now answers an editor's answers as `Runtime` does
               (`Instances::answered`), so `ArtifactOutcome` and `Rendered` reach their
               listeners too.
               - Left: a creation dialog's height (be-host's `CREATION_DIALOG_HEIGHT` and
                 `view_size`, which the root's child status does not carry yet).
               - Left: dismissing a creation dialog (`dismiss-child`, be-host's
                 `dismiss_creations`), which the root does not relay yet.
               - Left: no test makes a block through a creation dialog (an image's import).
             - 4g7b3l. Built: artifact settings. The workspace's settings dialog places an
               artifact settings child (`ChildContent::ArtifactSettings`), a dialog the root
               opens in the editor that exports the artifact's source, as an artifact
               (`InstanceRole::Artifact`, `Forwarded::open_artifact` with its exporter and
               settings, `EditorRegistry::artifact_editor`), asking for its settings view
               (`ViewId::ARTIFACT_SETTINGS`), whose height its placer hears as be-host's
               status says it (the room the view used). Apply commits the child; the host
               takes the editor's draft (`Forwarded::artifact_draft`) and keeps it as the
               artifact's settings, making it again through its session
               (`HostCore::store_artifact_settings`). Host test
               `be_root_in_place_of_the_hosts_ui_shows_an_artifacts_settings`. The artifact
               states reach the root's editors the way they reach be-host's own: the host keys
               the watches by app and instance (`InstanceEvent::ArtifactWatch`, heard under the
               root too) and `poll_artifacts` makes the states once, which root.rs hands the
               editors it serves (`Forwarded::set_artifact_states`). The apps be-host runs
               itself (an artifact's exporter) start and get frames under the root as under its
               own window (`start_frames`, `settle`). The root relays what a settings view
               edited (`ArtifactEdited`), and a commit its placer sends in the layout that
               removes the child still reaches that child's editor (`Children::released`).
               A watch an editor reported before it closed is dropped once heard
               (`HostCore::closed_watchers`). Both hosts keep accepted settings through
               `store_artifact_settings`. The settings view keeps its place's anchor space, and
               views it anchors (a select's list) open past the dialog, as anywhere but a
               preview (`ViewPlacement::anchors`; be-sdk dropped them for a settings view, which
               the platform had already moved out of it, so the list showed nowhere).
             - 4g7b3m. Built: host panels. be-host keeps no beui but its platform adapters,
               so it draws no panel: be-root draws them itself (the user's decision).
               be-sdk-root lists each host panel child placed and not hidden
               (`Children::panels`, a `PanelPlace`), reports it shown, and places the layer
               the root hands it there (`Children::show_panels`, layer ids from
               `FIRST_PANEL_LAYER`), framed, clipped and cut out as a child. be-root keeps a
               `BeuiSurface` per place (`guest/panels.rs`), drawing Performance
               (`StatisticsPanel`, fed by one statistics and memory feed for every such panel,
               the host's watch kept while any shows) and Menu (`HostMenu` as rows, built with
               the root's own menu by `MenuParts`, so both follow the host's views). Its menu
               lists every `HostPanel::ALL`, asking the session's editor to show the panel
               (`host.show-panel`, `Forwarded::show_panel`) as be-host asks its shell; the
               root's own statistics overlay is retired (one path, as under be-host). Panels
               are let go with the session. Host test
               `be_root_in_place_of_the_hosts_ui_draws_a_host_panel_the_workspace_places` opens
               the files' host menu (a Menu panel) and its Performance row.
               - Left: Block Stack State shows `PANEL_NOT_DRAWN` until the host's block stack
                 reaches be3:root. Running Apps lists the apps the root runs since 4g7g2a.
               - A pick in a Menu panel closes its popover, and the panel reports its rows'
                 size, since 4g7g2a.
             - One app crashing fails every child it runs: expected, as the pool shares one
               app per staged app. Apps may later isolate themselves by spawning more wasm
               processes (deferred, plans/deferred/backlog.md).
           - 4g7b3i. One live editor per place (the user's decision): a block placed twice
             gets an editor in each place, as two editor views of one open block each get
             their own. This replaces 4g7b3e's one editor per block, whose other places draw
             copies of its screen (`EditorKey`, twins, `copy_layer`): the copies go, with
             what they allowed (a main view's owner among its places, a preview drawn once
             at the largest).
             - Built: each child gets an `Editor` of its own (`reconcile`); the pool keeps
               apps only. `Editor::show` asks for its one place's main or preview view.
               Gone: `EditorKey`, `Pool::editors`, `editor_key`, `Child::copy`, `Child::owns`
               and `Editor::owner`, `copy_layer`, the main and preview places. An app running
               several editors was asked for its screens again on every settle, since
               `Embedded::show_editor` appended each editor's last, so their order flipped:
               they are kept in the order of their ids. be-host's own UI still shares one
               editor per block (`Editors`), until it goes. Tests: be-sdk-root's
               `a_block_placed_in_several_places_gets_an_editor_in_each`; host test
               `be_root_in_place_of_the_hosts_ui_shows_a_block_placed_twice_with_an_editor_in_each`.
           - 4g7b3j. A child never moves when clicked (the user's decision): clicking or
             focusing a child placed on a canvas, even one zoomed to fill the view, never
             moves or resizes it, nor does a side panel opening, closing or moving around
             it; a panel covering part of it keeps covering it, and the person zooms out to
             see it. Under the root, and in be-host too where it refits.
             - Built: neither refits. Under the root and under be-host a press on a card
               leaves it where it was, and its Cards panel opens over it; closing the panel
               leaves it there too. Host test
               `be_root_in_place_of_the_hosts_ui_hands_a_canvas_frame_to_the_editor_on_it`
               closes the panel now (painting
               `be_root_keeps_an_editor_in_place_as_its_panel_closes`); the guide states
               the rule (guides/apps/children.md, A child that takes the frame).
       - 4g7c. Anchored views placed outside groups (`anchored`).
         - Built: the root hands each view an anchor space (`screen-request.anchor-space`):
           the session's screen anchors anywhere in the window, in its points, and each child
           hands on its placer's, moved to its place and scaled by its zoom (`placed_space`),
           so its app opens a screen of its own for each view it anchors and reports how it
           hangs (`frame-report.anchored`). `Embedded::anchored` shows each painted one as a
           `Surface::Anchored` layer at its rect, over everything the session places
           (`Children::anchored_layers`), with the children placed in it, which takes it as a
           placer (its `AnchoredView::request`), within the bounds of the view it hangs from,
           stacked in the order they opened across apps. The root's input reaches it as a
           screen, where it takes presses (`frame-report.floating`), and a press on it leaves
           the keyboard where it is. One that asks for the keyboard (`keyboard`) gives it to
           the child placed in it once that shows, else leaves it with the screen of the view
           it hangs from, which hands its keys on and takes it back once the view closes, as
           be-host-runtime's `gives_keyboard` says (`Embedding::key_anchored`), once per view
           while its app keeps it open. A press closes what be-sdk-app-host's
           `anchored::dismissed_by_press` says (shared with be-host's compositor), told to the
           app on the screen of the view the chain hangs from (`input-batch.dismissed`) before
           the press, which still lands. A view a layout no longer has places nothing, so a
           closed popover's picker closes with it. The root's
           paintings carry anchored views too, and be-host places each painting at its own
           size within its layer's clip, as a screen asked to fit its content paints only the
           room it used. A dialog child is available at once, as under be-host, so its placer
           keeps it open while its editor opens; a child placed to fit its content reports
           the room its layout said it used (`layout-commit.sizes`, `Embedded::used`); and a
           dialog's editor registers no dock, so its placer's block keeps its own editor's.
           Tests: be-sdk-root's `anchored_views_hang_in_chains_from_their_editors_views`,
           be-sdk-app-host's `a_press_in_a_menu_closes_its_submenu_and_one_outside_closes_both`,
           and the host test `be_root_in_place_of_the_hosts_ui_shows_a_picker_a_canvas_places`,
           which opens the canvas's block picker, moves its highlight with Down, closes it with
           a press outside, opens it again, closes it with Escape and opens it once more with
           Enter on the Block button, which has the keyboard back.
           Left for later: `blocks-owner` (a modal anchored view that keeps input from its
           owner) is not honoured; an anchored view that leaves its bounds is not moved back
           into them (`AnchoredScreen`'s shift under be-host); no test yet has a submenu under
           the root, a zoomed or nested child anchoring a view, an editor closed while its view
           is open, or a raster other than 1.
       - 4g7d. Editors and the camera (`editors`, `editors/camera`), and the chords along the
         focus: Tab and F6 between surfaces, and the palette's (`palette`, `intercept`). The
         editors and the camera came with 4g7b3 (children, their frames, `place-content`).
         - 4g7d1. Built: the command palette. The root draws the one palette over every app,
           as be-host's own UI does (be-root's `guest/palette.rs`, on a surface and layer of
           its own over everything but the lock screen, taking the keyboard and giving it back
           to the layer that had it), so be-host tells the editors under `--root` that the
           host draws it (`draw_palette`, `open-block.host-palette`). Ctrl+Shift+P, which the
           root always intercepts but while locked, opens it and closes it; an editor's
           `shell-message.open-palette` opens it too (`Embedded::take_palette_ask`). It lists
           the live actions each screen last described (`frame-report.actions`, kept by
           `Embedded::actions_of`) of the editor whose view has the keyboard
           (`Embedding::focused_editor`), that screen's first, then of each editor placing it
           out to the session's (`Children::editors_around`), each under its app's name, the
           disabled after the rest, each placer's placing screen first
           (`Children::editors_around`'s `Around::placing`); choosing one gives the keyboard
           to the layer of the screen that described it and sends `app.run-action` there while
           it still describes it (`Embedded::run_action`, be-host's `action_screen`). An editor
           may ask for it as be-host's `may_open_palette` lets one: it shows a view, and one of
           its screens has the keyboard or the person picked from its frame menu within its
           last two layout commits (`Embedded::note_menu_pick`). It stays shut while the session
           is locked or the root's dialog or onboarding is up, and shuts as one comes up. Host
           tests `be_root_in_place_of_the_hosts_ui_lists_a_text_on_a_canvas_in_its_palette` and
           `..._opens_its_palette_from_a_frame_menu`, and be-root's
           `a_root_keeps_its_palette_shut_while_locked_or_in_a_dialog`.
           - Built: quick open (`PaletteMode::Blocks`, the workspace's Ctrl+P). An editor's
             `open-palette` for blocks opens the root's palette as quick open, which asks the
             host for the blocks it finds for what is typed (`host.find-blocks`, answered as
             be-host's own palette finds them, `compositor::quick_open`: the graph's blocks by
             name, those the root shows in an editor first, then the search index's hits, once
             it answered, be-host busy until then) as it changes, and opens the one chosen as the
             editor that asked would (`host.open-block`, routed as an editor's own `open-block`:
             the nearest editor placing it that shows blocks). Host test
             `be_root_in_place_of_the_hosts_ui_quick_opens_a_file_from_the_workspace`.
           - Built: be-host's own rows after every editor's, as its palette lists its own:
             Switch account while a session shows and the theme (`core-command.switch-account`,
             `cycle-theme`). Each editor's rows are named after its block once the host names it
             (`host.block-names`, `Around::block`), its app's name until then, as be-host's
             palette names them. Host test
             `be_root_in_place_of_the_hosts_ui_quick_opens_a_file_from_the_workspace` (its theme
             row); painting `be_root_moves_the_keyboard_back_to_the_files_with_shift_f6` now
             matches be-host's.
             - Left: Lock, which be-host's palette lists while its lock screen runs, comes with
               4g7g's lock.
             - be-root's `host_rows` copies be-host's `HostActions` (`src/ui.rs`); the copy goes
               when be-host's palette goes with `src/ui` (4g7g2).
           An editor a joined dock's tab shows is kept unplaced, the workspace's still
           (`Children::opener_of`), and any screen its layout has offers its actions, painted
           or not, as be-host's `offers_actions` keeps a main view's: a canvas on the
           workspace lists its File details between its text's and the workspace's.
         - 4g7d2. Built: F6 between surfaces. The root intercepts F6 and Shift+F6 but while
           locked, and moves the keyboard to the next app's screen or the previous
           (`Embedding::cycle_focus`), in the order the layers drawn last show them, as beui's
           `forward::cycle_focus` moves it between be-host's app views in the order they are
           drawn (the files', the text's under the canvas's hole for it, the canvas's and its
           tool bars', the workspace's); not while the root's palette, dialog or onboarding
           holds the keyboard. Over a layer that captures presses (an app's modal dialog, a
           menu) only the screens from it up take part, as beui cycles only the views of its
           topmost focus-trapping layer; a popover such as the canvas's block picker is no such
           layer under either, and F6 moves the keyboard out of it. A `Delivery` carries the
           modifiers held as it was routed, which tell Shift+F6 from F6. Host tests
           `be_root_in_place_of_the_hosts_ui_moves_the_keyboard_between_views_with_f6` and
           `the_host_moves_the_keyboard_between_views_with_f6`, with the same paintings.
           - Left: Tab between surfaces. Under be-host an app's view takes Tab, as it takes
             every key, and Tab in the host's own UI reaches the app views among its controls;
             under the root, Tab in a surface of its own (its menu, a host panel) wraps within
             that surface's document. Handing Tab on at a document's ends needs beui to say
             when Tab would wrap.
       - 4g7e. Desktop windows (`desktop`): program windows as tabs, over the Wayland and
         win32 hosts' surfaces, which stay the host's.
         - 4g7e1. Built: the desktop shell under the root. `--root` takes `--desktop` (no
           longer refused), which makes the desktop app the session's editor, its bars shown
           (`HostCore::run_desktop_shell`); the desktop's OS services came back with 4g7g1
           (`HostCore::run_as_desktop` under the root too). The apps the root embeds are told its host's wall clock with each frame
           and its UTC offset as they say hello (be-sdk-root's `set_clock`, from
           `frame-request`), so the clock reads as be-host's. Host test
           `be_root_in_place_of_the_hosts_ui_shows_the_desktop_shell`, beside be-host's own
           painting of the same. The root's menu button stays at the top right, its one way
           into the host's menu.
         - 4g7e2. App windows (`HostView::Window` views: a session the Apps panel opens, a
           window an app opens): floated by the root as be-host's `compositor/desktop.rs`
           floats them (be-sdk-window-stack), moved and resized by their grips and
           Super+drag, kept on the displays' work areas. Only the desktop session's windows
           float (4g7e2a): the root asks children without windows, so the windows a child's
           app opens are drawn in its own views. In parts:
           - Built first: a session the desktop's Apps panel opens is a tab of the desktop's
             own dock window, drawn in its main view, and its workspace's dock joins that
             window's as under be-host. A block's editor placed in a dock tab's body is known
             to the docks before it is first asked for its screens (`Children::settle`
             registers it, `Editor::register_in_tab`), so it is asked for its frame docked
             from the first: a beui editor keeps the frame it first laid out until its dock
             holds something or is asked (be-sdk-beui's `DockedTabs::key`), and one asked
             undocked first never declared its dock. An editor of a block the docks already
             know another editor of is left, since they know one per block.
             - Left, under be-host too: an editor first laid out undocked and later moved into
               a dock tab's body keeps its undocked frame (`DockedTabs::key`). Host test `be_root_in_place_of_the_hosts_ui_floats_a_window_the_desktop_opens`,
             beside be-host's own painting of the same.
           - 4g7e2a. Built: `open`, `close`, `raise`, `place` and `resize`. The host says
             which editor's windows it shows as its own (`editor-app.hosts-windows`: the
             desktop shell under `--desktop`, as be-host's own UI floats them), and the root
             asks that session screen with windows. Each window the editor opens from it
             (`window-request.open`) be-sdk-root's `Embedded` adopts as be-host-runtime's
             `adopt_window` does: asked for at its size (`HostView::Window`, with windows, its
             views anchored from where it shows) beside the screens the root asks for
             (`Embedded::show`), floated where its placement says (at the pointer, over its
             opener) and stacked as be-host's desktop stacks them (be-sdk-window-stack, in
             be-sdk-root's `floating`), until it closes or its screen leaves the layout. be-root
             draws each over the session, the last raised on top, with the children it places
             (`Embedded::window_layers`, `Children::layers`), and paints them for drive. So a
             desktop session's window be-host's own UI opened shows again when the root starts
             on the same data, as be-host started again restores it. Host test
             `be_root_in_place_of_the_hosts_ui_floats_a_window_the_desktop_opens`; be-sdk-root's
             `floating::tests`.
             - Left: windows of a child's app (an editor placed in the session) are drawn in
               their own views, as the root asks children without windows; and the pointer an
               `at-pointer` window opens at is the last the main window saw.
           - 4g7e2b. Built: `begin-move` and `begin-resize`. A press on a window the root
             floats raises it, with the windows opened over it, and notes where the pointer was
             (`floating::press`); a move or resize the app asks for next is held from there
             (`floating::Held`), and the root takes the main window's pointer moves itself
             while one is held (`Embedding::input`, `Embedded::follow_held`): the window
             follows the pointer (be-sdk-window-stack's `drag`), asked for where it moved and at
             its new size, until the pointer is released, which the app hears. Host test
             `be_root_in_place_of_the_hosts_ui_moves_a_window_the_desktop_opens_by_its_grip`;
             be-sdk-root's `floating::tests`.
             - Left: the springs be-host's desktop pulls a moved window to the displays' edges
               and other windows with (`Spring`), Super+drag on any window, and a gesture held
               by the pointer that began it (be-host's `Gesture::pointer`): under the root any
               pointer's moves follow it.
           - 4g7e2c. Built: levels, host placements and work areas. A window opened `above`
             stays in front of the app's normal ones, and one `fullscreen` is never kept in a
             work area (be-sdk-window-stack's `Stacked`). Each window is asked for with the
             host's place for it (`screen-request.host-place`, where it was put), which the app
             may open it at again (`window-placement.host`). The work area its opener's frame
             report keeps (`frame-report.work-area`, the desktop's view less its bars) keeps each
             window but the one moving with its grip on it, as be-host's desktop does
             (`note_work_area`, `keep_in_work_areas`): kept again as the area changes, as the
             root asks its screens, and once a move ends (`floating::keep_in_work_areas`).
             be-sdk-root's `floating::tests`; host test
             `be_root_in_place_of_the_hosts_ui_keeps_a_window_dragged_onto_the_bar_clear_of_it`.
             A move or resize follows a finger or a pen as well as the mouse, and ends as it
             lifts (`Embedded::follow_held`, host test
             `be_root_in_place_of_the_hosts_ui_moves_a_window_the_desktop_opens_by_its_grip`).
             - Left: `above` and `fullscreen` are tested in be-sdk-window-stack alone, not
               under the root.
             - Left: a window opened over one being moved moves with it but is kept in the
               work area each time the root asks its screens, so while held over a bar it can
               lag there, as under be-host.
             - Left: one display, the root's window: a window is kept within the work area of
               the view it opened from, not of the display it is on.
             - Left: a window carried over the desktop's bars is drawn above them under the root
               and takes the presses there; be-host draws the bars above it, so a press on the
               Windows bar's chip reaches the shell (the deleted
               `a_window_dragged_over_the_desktops_bars_passes_beneath_them` asserted it, and
               `be_root_in_place_of_the_hosts_ui_keeps_a_window_dragged_onto_the_bar_clear_of_it`
               checks only the release). The root floats windows above the view they open from,
               bars included, which drive's `hit` cannot see under the root.
         - 4g7e3. Program windows as tabs (`child-content.window`): the root places each as
           a `Surface::Host` layer, which the host composites and routes input to, and relays
           its status (title, icon, raised, fullscreen) to its placer. Under be-host's own UI
           the platform's `DesktopHost` (be-host-desktop; the Wayland compositor on Linux)
           is driven by be-host's shell, and a window is a forwarding catcher it draws
           (`WindowView`). Under the root, `RootShell` drives `DesktopHost` under `--desktop`
           as be-host's shell does (`create`, `start`, `before` and `after` around its
           document's frame, `exiting`, `environment`), the core publishes the window list
           (`HostCore::publish_windows`), which the root's apps hear (`Forwarded::step`) and
           the session's editor alone as the shell (`Forwarded::set_shell`). A window an
           editor places is a `Surface::Host` layer at its place (be-sdk-root's `Children`),
           whose pixels are the window's logical pixels: `RootShell` configures the window to
           the layer's size (`DesktopHost::place_windows`) and draws its surfaces' textures
           where the layer shows it (`DesktopHost::picture`, the compositor's
           `Windows::picture`), and `drive paint` paints them as under be-host. What the
           root's router delivers to a window's layer (hit whole while its child takes input)
           the root hands its host with its frame (`frame-done.host-input`, be-sdk-root's
           `Embedding::take_host_input`), and `RootShell` hands it the compositor as the
           window's view would catch it (`DesktopHost::deliver`, beui-types' `Catch`,
           be-host-wayland's `Windows::deliver`): the pointer, the keys and the keyboard's
           focus. drive's `settle` waits for a window shown to draw what it was configured to
           (`Compositor::busy`). Host tests run a program of their own,
           be-tool-wayland-window (`HostTest::open_test_window`), which turns another color
           and says so in its app id once pressed or typed into, stopped before the host
           restarts. Host tests
           `be_root_in_place_of_the_hosts_ui_lists_a_programs_window_on_the_desktop` and
           `be_root_in_place_of_the_hosts_ui_hands_a_programs_window_its_input`: the windows
           bar lists it, the desktop shows it in a tab, and a press and a key reach it, under
           be-host and the root.
           - Left: where the compositor thinks a composited window is (`place_windows`) is
             its layer's origin, upright and unscaled, which its popups follow: a window
             placed zoomed or turned hears its pointer right (the root's router delivers it in
             the layer's pixels) but opens its popups where it would be unzoomed and upright.
           - Left: a drag a program starts (a Wayland data-device drag, a window's move) is
             carried over windows by what the pointer is over (`Over`, from a view's catcher
             under be-host), which `Catch` leaves empty: under the root it stays over the window
             it began on.
           - Left: a program window's tab sits at about (186,186) under the root but
             (154,154) under be-host's own UI (`be_root_lists_a_programs_window_on_the_desktop`
             beside `the_host_lists_a_programs_window_on_the_desktop`): the desktop's dock places
             it differently when laid out under the root; not yet looked into.
           - Left: a window's popups (menus) show only within its place, clipped by its layer,
             where under be-host they hang outside the window's view; and the pointer's shape
             a program asks for is not shown under the root, which shows its own
             (`frame-done.cursor`).
           - 4g7e3d. Built: each window's status to its placer. be-sdk-root tells its host
             every window child placed, hidden too, by its window (`shown-child.window`), and
             be-host words its status from the window's as it keeps it
             (`DesktopHost::window_status`, be-host's `with_window`): its title, icon, group,
             raises, bell, minimizes, full screen ask, notice and menu ask, available to the
             shell alone (`Forwarded::is_shell`), worded again each time one of a view's windows
             changes (`windows_restated`). The root relays a `close-child` to its host
             (`tell-shell`), which closes the window that child shows (`close_window`), as
             be-host's own shell closes one. Under the root the tab and chip are named by the
             window's title, and a window minimizing itself is hidden, as under be-host. Host
             tests `be_root_in_place_of_the_hosts_ui_lists_a_programs_window_on_the_desktop`,
             `be_root_in_place_of_the_hosts_ui_hands_a_programs_window_its_input` and
             `be_root_in_place_of_the_hosts_ui_closes_a_programs_window_from_its_tab`.
           - Left: of what be-host's core asks of its window (`host::finish`), `RootShell`
             hands on only the close: its repaints (honoured, a root showing an artifact's
             settings never settles), a copy, a paste, the pointer grab, full screen and file
             picks are dropped under the root, and a pick's slot dropped leaves the app's pick
             unanswered (be-host-blocks' `serving/services.rs`).
           - Left: no test shows a program window that minimized itself coming back when the
             desktop shows it again from its chip, under the root or under be-host.
           - 4g7e3e. Built: be-host closed with a program window open answers drive's `close`.
             Its session ends first, its programs' windows asked to close (`Power::close`),
             under the root too, which has no screen lock to run it (`run_screen_lock`); be-host
             is busy while it ends, and a `close` the program put off (`Phase::Closing`,
             beui-layer-drive) is answered as closed once the program closes its window. A host
             test closes the host with its programs' windows open; it still ends them before a
             restart, so the desktop starts again without their placeholders.
       - 4g7f. Built, before 4g7e2, whose tests press windows by name: drive's `tree`,
         `find` and presses by name read the root's accessibility tree. While be-host asks
         for it (`frame-request.describe`, set as be-host-runtime's `describe` says: a driver
         or a screen reader), the root asks its apps to describe their screens
         (`set_describing`) and answers its whole tree (`frame-done.accessibility`, an AccessKit
         `TreeUpdate`): a window whose children are what each layer drawn last shows, in
         z-order (`Embedding::describe`), each grafted in a document of its own
         (be-sdk-app-host's `Graft`): its own surfaces' documents and the screens its apps
         described, placed by their layers. Each of its own surfaces describes itself only
         while asked (`BeuiSurface::set_describing`, its whole tree on the first frame after,
         then what each frame changed, `take_description`), and every surface's changes are
         grafted whether its layer shows or not; a surface that went lets its graft go, and
         one made in place of another under its id is a new graft (`OwnTree::serial`). Each
         graft is sent whole the first time and then only what changed (`Graft::grafted_yet`);
         while the host asks for no tree every graft is let go, so the next tree is whole.
         be-host grafts that tree under its window as it grafts an app's screen (`root.rs`'s
         `publish_tree`), and asks for a frame as it starts asking. `paint`,
         `settle`, `synced` and `offline` already reached the root (its paintings, `owed`, the
         host's block stack). Host test
         `be_root_in_place_of_the_hosts_ui_names_what_it_shows_to_drive`, be-root's
         `a_root_describes_its_surfaces_once_asked_and_those_it_opens_after` and be-sdk-root's
         `the_roots_tree_grafts_each_surface_where_its_layer_shows_it`.
         - Left: the web has no `--root` yet, so no web host reads `frame-done.accessibility`;
           it will once be-host's web build runs a root.
         - Built since (4g7g2e): accessibility actions on the root's nodes (a screen reader's
           press, focus, a value set, drive's `a11y`) reach the root. be-host takes them on the
           root's graft, back in the root's ids (`Graft::app_node`), and hands them over in
           order with the input (`be3:root`'s `input.act`); the root does each where its node
           is (`Embedding::act`): on its own surface's document (`BeuiSurface::act`), or on
           the app's screen (`app.node-action`), which takes the keyboard first for one that
           focuses, as under be-host. Under the root:
           `a_control_focused_in_the_desktops_apps_panel_reads_as_focused`. Left: an action's
           data is handed on as it came, so what it names in the tree's terms is not mapped to
           the node's own (`SetTextSelection`'s node ids, `ScrollToPoint`'s point,
           `SetScrollOffset`'s offset); and a dock whose host withdraws it for good keeps its
           tabs' windows until its editor goes (`DockedTabs`'s drop).
         - Left: a layer's turn (`placed_transform`'s rotation) is not in its graft's
           placing, which only translates and scales.
       - 4g7g. be-host brings back under `--root` what the host keeps, each answering the
         capability 4g6 gave it (the block stack's `core-view`, commands and secrets came
         with 4g7b2a): the login session's lock and PAM (with its
         triggers: Super+L, idle and suspend lock through `host.lock`, since be-root's menu,
         like be-host's, has no Lock entry, and a person on the root has no other way to
         lock), the displays' keep changes, and the clipboard and notices already wired; then the
         root becomes the default (4g7g2d: sooner, its gaps fixed after, as the person decided;
         small visual differences from be-host's own UI are accepted, so a counterpart's paintings
         need not match be-host's), and once the web runs it too and the host tests that drive
         be-host's own `src/ui` have counterparts, be-host's `src/ui` and `src/compositor` go,
         with the copies
         noted above (`SlowSave`, the memory graph). With be-host's `panel_icon`
         (`src/ui/organization.rs`) gone, be-root's `panel_glyph` and be-sdk-shell's
         `panel_icon` fold into one. In parts:
         - 4g7g1. Built: what the host keeps of the platform, under `--root`. `RootShell` starts
           and stops it as be-host's `Shell` does (`HostCore::start_platform`, `stop_platform`:
           the input devices, the displays, the login session on a seat it owns), begins the
           host's frame as `Shell` does (`frame::begin`: the host's clock, which the lock's wait
           and the displays' question count on) but does not end it as `Shell` does, since the
           core's repaints are not the root's (4g7e3d): `root/platform.rs` asks for the frames
           the lock and the displays need itself (`Platform::due`), and `--root` runs as a login session (`BEUI_PLATFORM=drm`, no longer
           refused). In a login session and under `--desktop` it runs the screen lock, and under
           `--desktop` the desktop's OS services as be-host does (`run_as_desktop`: power and
           Quick settings' power row, notifications, the tray, screenshots, media keys).
           `root/platform.rs` serves the root each frame: `host.lock` from the login session's
           `ScreenLock` (its user, whether a password is checked, why the last was refused, the
           power actions be-host's lock screen offers, and the end of the wait after failed
           passwords on the root's clock as `retry-at`), `host.lock-session` locking it,
           `host.unlock` handing PAM the password, `host.lock-power` doing an offered action while
           locked; `host.displays` from the displays' guard (`display::prompt`, its revert time
           on the root's clock), `answer-display` keeping or reverting the round asked. Its
           triggers lock it as under be-host's own UI: idle and the displays turning off (the
           root's input counts as the person's, `Document::note_input`, which the desktop host
           counts idle time from), logind's Lock and a suspend (held back until the root drew
           two frames since it was shown the lock), Quick settings' Lock; and Super+L, which
           be-root intercepts while the host can lock and asks the host with
           (`host.lock-session`; be-root's `a_root_asks_its_host_to_lock_on_super_l`). Host test
           `be_root_in_place_of_the_hosts_ui_locks_the_screen_on_super_l`, beside be-host's own
           lock screen; `be_root_shows_the_desktop_shell` now shows the Status bar's power
           glyph, as be-host's does. Clipboard and notices were already wired as 4g3 and 4g4
           say (`clipboard`, `show_notices`, `answer_notices`).
           - Left: no host test keeps or reverts display settings: headless be-host has no
             displays to change (`display::set_screens` comes from DRM), so be-root's
             `a_root_asks_to_keep_display_settings_its_host_changed` is what covers it.
           - Left: the login session's "drawn twice" before a suspend counts the root's frames
             after it was shown the lock rather than frames whose layer list holds its lock
             layer, which the host cannot name.
           - Left: the lock layer per display a real root shows (4g7, above): be-root shows one
             over its one window.
           - Left: a GPU device lost under the root ends be-host (`RootShell::renderer_replaced`
             stops the root, whose children drew on the lost device), so under `--root` as a
             login session it ends the whole session, where be-host's own UI moves to the new
             device (`be_host_runtime::replace_gpu`). Restarting the root and its instances on
             the new device would keep the session.
           - Left: unlocking with a password has no host test (PAM needs the machine's
             password); be-root's `a_root_shows_its_hosts_lock_screen` covers handing it over.
           - Left: what 4g7a2 left to be-host's menu (its other debug panels; the invite's
             Share; the web's local account note). About, Close be-host and the inspector came
             with 4g7g2a, the invite's QR code and Invite member inside Members with 4g7g2b.
         - 4g7g2. The root becomes the default (4g7g2d), and be-host's `src/ui` and
           `src/compositor` go once the web runs the root too (4g7g2c) and the host tests that
           drive be-host's own UI have counterparts under the root. Space does not hold this
           up (decided by the user): when `src/ui` goes, be-host stops offering Space
           (`BEUI_LAYERS=space`, the headset) and its three Space host tests go, and Space keeps
           working in beui-demo until plans/space_in_a_guest.md brings it back to be-host. The
           guides that run Space on be-host (guides/common_commands.md, guides/running/drive.md,
           guides/beui/space.md) say so. Surveyed: the host tests
           that drive `src/ui` or the compositor's palette by its test ids (`host.*`,
           `account.*`, `sessions.*`) and have no counterpart under the root, each to run under
           the root. A counterpart's paintings need not match be-host's: small visual
           differences are accepted, and behaviour may change where it improves. Each
           counterpart (`be_root_in_place_of_the_hosts_ui_...`) did what be-host's test does,
           first under be-host's own UI and then, restarted on its data, under the root,
           painting both, until 4g7g2d dropped the be-host halves and the be-host tests they
           mirrored:
           - 4g7g2a. Built: the first three groups below. be-root gives its account dialogs
             (`account.*`, `host.remove-account.*`), its menu's rows (`host.menu.*`), its
             organizations' join (`host.join.*`) and its sessions (`sessions.*`) be-host's
             test ids, and sizes its alerts at beui's default width as be-host does. The host
             menu panel is be-host's own: it reports its rows' size as the child's intrinsic
             size, so its popover grows to them; a pick or Escape says it is done
             (`shown-dialog.done`, which the host tells the placer as the dialog accepted), which
             closes it; placed in an edge-anchored view it is a sheet the root draws itself
             (`PanelPlace::sheet`). The root's shell's `set-phone-layout` reaches every app the
             root embeds (`Forwarded::phone_layout`, `frame-request.phone`, `FrameSpec::phone`),
             so the files open the menu as a sheet on a phone. The menu gained About (the root's
             own dialog, from core-view's `about`), Close be-host (`can-close`, core-command
             `close`) and Inspector (core-command `open-inspector`, which opens the host's own).
             Running Apps lists the apps the root runs (be-sdk-root's `Embedded::app`), each
             with Kill and Crash (`Embedded::stop`); the session's app stopping once it ran
             asks for the session picker, as be-host does when its shell stops, with a toast of
             the root's own saying it stopped, unless it was killed. be-host's `--dev-workspace`
             no longer opens an organization of its own choosing after a restart resumed one.
             - Running Apps lists every app the host found staged (`block-catalog.apps`) beside
               those the root runs, with how many instances run each, since 4g7g2d; and it is
               pushed (be-sdk-root's `when_apps_change`), no longer compared each frame. Left:
               each runtime's surfaces, which the root does not know.
             - A child's app that stops, or that Running Apps crashes, says so in a toast as the
               session's does, named by its app's name, since 4g7g2d (`Root::settle_apps`).
             - The root's own menu button gives way to the session's editor while it runs, since
               4g7g2d: the editor opens the menu from a button of its own (the files' Account
               and settings, the desktop's Apps panel), as under be-host's own UI.
             - The root focuses the server address when Another server is chosen; be-host's own
               dialog does not. Kept, as the better of the two (4g7g2d).
             - The kill counterpart runs on a host of its own since 4g7g2d, which no longer
               starts be-host's own UI first.
           - Accounts and onboarding (4g7g2a, built): `a_local_account_needs_only_a_display_name`,
             `adding_an_account_chooses_a_local_or_custom_server`,
             `removing_a_local_account_asks_first_and_names_what_is_lost`; counterparts
             `..._adds_a_local_account_with_only_a_display_name`,
             `..._adds_an_account_on_a_local_or_custom_server`,
             `..._asks_before_removing_a_local_account`.
           - The host menu (4g7g2a, built): `the_host_menu_opens_under_its_button`,
             `on_a_phone_the_host_menu_rises_as_a_sheet_it_draws_itself`,
             `the_desktops_bars_hold_their_place_empty_and_their_grips_open_their_menu`;
             counterparts `..._opens_the_host_menu_under_its_button`,
             `..._rises_the_host_menu_as_a_sheet_on_a_phone`,
             `..._holds_the_desktops_bars_and_opens_their_grips_menus` (which counts the scroll
             views holding the menu, since the tree lists the bars' before it under the root).
           - Organizations and sessions (4g7g2a, built but one):
             `the_organizations_screen_takes_an_invite_link`,
             `killing_the_desktop_shell_shows_the_session_picker` and
             `a_wait_names_an_app_that_stopped_instead_of_running_out`; counterparts
             `..._takes_an_invite_link_on_its_organizations`,
             `..._shows_the_session_picker_once_the_desktop_shell_is_killed`,
             `..._names_an_app_that_stopped_while_a_wait_ran`. Left:
             `players_carry_on_with_the_next_host_once_the_first_closes_the_world`, skipped as
             a known flake.
           - Built (4g7g2b): members, invitations and agents. Counterparts under the root, on a
             device of a test's server that restarts as the root (`HostTest::drawn_device`,
             `restart_as_root`) or starts as it (`HostTest::root_device`):
             `be_root_in_place_of_the_hosts_ui_lists_an_organizations_members_and_their_roles`,
             `..._warns_of_a_member_no_invitation_signed_in`,
             `..._shows_the_link_to_send_the_invited_person` and
             `..._creates_an_agent_in_a_personal_organization`. be-root's menu entries, Members,
             Invite member and Agents carry be-host's test ids and layout (Members' and Contacts'
             Remove ask over the list): Members' Invite member
             closes it for a new link, Invite member is its own dialog with the link's QR code
             (`be-lib-qr`, which be-host's draws with too), and Agents' credentials copy from
             their fields and Done closes it. Their paintings match be-host's but for the agents'
             proxy note, which names the host's default server where be-host's names the hosted
             service.
             - Left: Invite member offers no Share, as the root's host has no share sheet to
               ask for.
           - Built (4g7g2b): contacts and share links. Counterparts
             `be_root_in_place_of_the_hosts_ui_asks_before_connecting_two_accounts_by_a_contact_link`,
             `..._keeps_the_key_it_saw_of_a_contact_the_server_rolls_back`,
             `..._asks_before_leaving_a_workspace_someone_shared`,
             `..._asks_before_opening_a_block_someone_shared_by_a_link`,
             `..._opens_a_share_link_for_an_outsider_as_a_guest` and
             `..._lets_a_player_dig_through_the_editor_that_hosts_the_hunt`. be-root's Contacts
             and Open a share link are be-host's: the contact link shows in the list, and
             Connect? and Open this block? ask over it, Escape going back to the link; the
             contacts' rows and the offer are worded as be-host's, and the root's alerts are
             beui's dialog width as be-host's. Under the root be-host now hands an editor's
             Leave to the root's question (`instance_heard`), and opens a block the person may
             only join as a Join member (`editor_of`), as its own UI does. Their paintings match
             be-host's but for the gem hunt's whole window: the root's menu button covers the
             workspace's Close pane button, and the files' row of the open hunt is not
             focused.
             - Left: `keep_hosting_outlives_the_editor_until_stop`, a known flake. Under the root
               be-host still drops an editor's other block commands (Share, Export, Keep
               hosting and the rest, `instance_heard`), and the workspace's dock names no panes
               (be-host's `Pane "Files"`), so the guest's files are cropped by
               `#workspace.files`.
           - The palette (`src/compositor`). Built: each of be-host's palette tests has a
             counterpart under the root, its paintings compared with be-host's: `quick_open_goes_to_a_file_and_the_palette_offers_the_workspaces_and_hosts_actions`
             (`be_root_..._quick_opens_a_file_from_the_workspace`), `quick_open_finds_a_word_typed_in_a_text_and_opens_it`
             (`..._quick_opens_a_text_by_a_word_inside_it`), `the_host_palette_lists_the_desktops_window_keys`
             (`..._lists_the_desktops_window_keys_in_its_palette`),
             `ctrl_tab_leaves_the_workspace_tabs_alone_while_the_host_palette_is_open`
             (`..._leaves_the_workspace_tabs_alone_while_its_palette_is_open`) and
             `the_host_palette_lists_a_text_on_a_canvas_before_the_canvas`
             (`..._lists_a_text_on_a_canvas_in_its_palette`). They differ from be-host's by the
             root's menu button, and: quick open's text opened at a word shows no selection and
             the All tabs chevron the test pressed keeps its focus ring
             (`be_root_quick_open_opens_a_text_at_the_word_it_found`); that chevron shows
             pressed in the list of hits (`be_root_quick_open_lists_a_text_by_a_word_inside_it`);
             the files' filter field the window keys' test pressed keeps its ring
             (`be_root_lists_the_desktops_window_keys_in_its_palette`). What they needed:
             - The person's preferences: `frame-request.preferences` carries them as be-host
               resolves them (its display settings over the system's, which `RootShell` now
               applies as `Shell` does); be-sdk-beui-root's documents take them as the
               system's, and be-sdk-root tells them to the apps it embeds as they say hello and
               as they change, so the theme row turns the root light.
             - The session's editor's intercepted keys (`window-requests.intercepted-keys`):
               be-sdk-root's `Embedding::intercept_for` (be-root names the session's screen)
               routes its command chords and media keys to the root's layer with the root's own,
               and hands them on to its screen as `intercepted-key`, with its modifiers let go
               one by one, unless the focus is on that screen or a surface of the root's own
               (its palette), where they go to the focus (be-sdk-root's `intercept`), as
               be-host's `compositor::intercept` does: the workspace's Ctrl+Tab over a text.
             - A block quick open opened at a search hit tells its editor where once it opened
               in its app (`Forwarded::reveal`, be-host's `Reveals` kept for the root's opens).
               No test asserts that it was told: the painting that would show it is the one
               below.
             - Left: under the root the text quick open opened at a hit shows no selection,
               though its editor is told where (`editor-event.reveal`) once open; under be-host
               the word is selected. 4g7g2d tried keeping a child's keyboard ask waiting while a
               surface of the root's own (the palette) has the keyboard, rather than dropping it,
               which changed nothing, and took it out again; whether the text never puts its
               saved position back under the root (`select_where_opened` waits for it) is not
               found yet.
             - A session window the desktop's Apps panel opens takes the keyboard into its
               files under the root since 4g7g2e's keyboard group (`Children::hand_on`;
               `typing_after_a_new_session_opens_reaches_the_session`). Its counterpart presses the window's files before
               Ctrl+Shift+P; quick open's counterparts press a control of the workspace's own,
               since Ctrl+P from the files' filter field opens nothing.
             - Taps the session's editor intercepts (`key-chord.tap`, Super alone) reach it as
               `input.intercepted-tap` since 4g7g2d, beside the key's own press and release, as
               be-host's `intercept_keys` hears beui's (be-sdk-root's
               `a_tap_of_super_alone_reaches_the_session_beside_the_key`). Left: the intercepts
               of a window's editor (`hosts-windows`), which be-host also takes.
           - 4g7g2c. `--root` on the web, before which be-host's web build keeps its own UI and
             `src/ui` cannot go. In parts:
             - 4g7g2c1. Built: a linked root on the page. be-wasm-root-host's web `Root::load`
               runs a pure root as before, and links one that imports more (the app libraries,
               be3:gpu: the real root) as an app is linked in its worker, through the app.js
               beside it (`link_root`): its gpu shim answers the root's be3:gpu on a device of
               the page's own, and the root's own surfaces show on canvases the page names
               (`Root::show_surface`, `forget_surface`, `paint`), one linked root a page at a time, since
               the gpu shim is one per page (`stop` lets it go when the root is dropped). It has a
               WASI of its own on the page
               (be-wasm-pure-wasi seeded from the browser's randomness, the page's clocks), since
               the page's module keeps wasi.js bound to its own memory; app.js takes a WASI of its
               own for it (`link`'s `wasi`). dylink.js and app.js instantiate asynchronously, as
               the page's main thread must a module past 8MB. be-wasm-root-web-testing's
               `a_linked_root_draws_its_own_surface_on_the_page` links be-sdk-root-testing's root
               and reads its colour back from the canvas.
             - 4g7g2c2. Built: app surfaces on the web (4e1's web half). A linked root's sandbox
               draws (be-wasm-sandbox-host's web `Server::with_display`): the staged apps it
               spawns boot through app.js with a device of their worker's own, not worker.js,
               and the page hands an app's worker a canvas for a surface the layer list names
               by handle (`Root::show_app_surface(id, canvas, instance, surface)`,
               `forget_app_surface`; `Instance::show` posts app.js's `show`), which the worker
               draws into as the app presents. be-wasm-root-web-testing's
               `an_app_a_linked_root_spawns_draws_into_a_canvas_its_worker_is_handed` shows the
               triangle be-sdk-root-testing's root spawns on a canvas of the page's.
               - Left for 4g7g2c4: placing each canvas by the layer list as CSS (its transform,
                 clip, opacity and order, be-host-runtime's web `canvases` and `overlay`), and
                 a child's preview (app.js's `export`, `import`).
             - 4g7g2c3. Built: the web `Root`'s `on_wake`, as the native one has (Left of 4e5c):
               a wake while no frame is drawn (an instance answering, a compile finishing, the
               root waking itself, the page answering what it waited on) calls the page's, from
               the microtask the wake queued, so a page that draws on demand asks
               `requestAnimationFrame` for a frame. be-wasm-root-web-testing's
               `a_root_with_something_to_step_between_frames_wakes_its_page`.
             - 4g7g2c4. be-host's web build runs `RootShell` (`?root=`), its native-only parts
               (the desktop, program windows, the login session) left out, with a web
               counterpart of the root's host tests where one exists. In parts:
               - 4g7g2c4a. Built: `?root=APP` on be-host's page runs the staged root `APP` in
                 place of its own UI, as `--root` does natively: one `RootShell` for both
                 (src/root.rs, with what it serves in `root/serving.rs`), whose frames show
                 natively on the window's device (`root/window.rs`) and on the web in canvases
                 of the page's (`root/page.rs`): each layer of the root's frame a canvas in
                 `#layers` above the host's canvas, placed and stacked by be-host-runtime's
                 `canvas_style`, the root's own surfaces drawn on the page's gpu shim and its
                 apps' screens and anchored views by their workers. The root loads
                 asynchronously and a frame it answers after its children shows from the next
                 host frame. be-host's `:web` stages be-root as `:native` does, and the host's
                 worker finds its glue's inline snippets (be-worker.js). The sandbox API's
                 `instance.started` answers once an instance's module is loaded and linked,
                 and be-sdk-root starts an app's session, with its while to say hello, from
                 then, as be-host-runtime does from its backend being ready: on the web
                 linking an app in its worker takes longer than that while.
                 `//crates/be-host:root-web-host-test` signs in, opens `?root=be3.root`, finds
                 the workspace's files in the root's tree and reads the root's canvas and an
                 app's screen.
               - 4g7g2c4b. Web counterparts of the root's host tests where one exists, as
                 `web-test/` scripts, with what they need. The root's canvases are
                 be-host-runtime's `Canvases`, as an app's screens under be-host's own UI are
                 (`DrawsCanvases`: the root's page and its apps' workers draw them): a layer that
                 shows another surface of the same app keeps its canvas, and a canvas whose layer
                 leaves the list stays hidden while its app holds its surface
                 (`Root::holds_app_surface`, from the surfaces an app's worker reports it let
                 go of, app.js's `released`) or the list names it unshown. The root keeps the
                 last frames of views it hides, as be-host does (guides/apps/runtime.md, Layout
                 and present commits): be-sdk-root's `Embedded` keeps them through its `Run`'s
                 `Shown`, names each its frame does not show as a layer that is not shown
                 (`Embedded::kept_layers`), and shows a view shown again from it until its new
                 frame is taken in, or, where that present did not paint the view, until the app
                 paints it (the kept frame goes back to being what it last painted of the view,
                 and is kept again if the view is hidden first); be-host keeps what a surface the root's list names showed
                 (natively `Root::retain`, on the page a hidden canvas), so a tab shown again
                 shows its last frame at once (`:root-shown-again-web-host-test`). be-root fills
                 its own surface, under everything, with the backdrop of the view its session
                 shows (`Embedded::backdrop`), drawn rather than cleared to
                 (`:root-grown-web-host-test`); the grown script now has every clear the page
                 makes clear to magenta, WebGPU's too, since the host's canvas clears to
                 transparent, which fixed `:grown-web-host-test`. The page runs be-root by default
                 (`?root=none` for be-host's own UI, and that alone where the bundle stages no
                 be-root, as `:web-dist`, whose apps ship beside it, does not yet), idles under it
                 (the host asks the root for no frame while one it asked for is still drawing, a
                 frame the root answers inline wakes no other, and one the root rang for between
                 frames is asked for: `Surfaces::rung`, which drive's `paint` waits on, since an
                 app answers the root's `paintings` after its frame ended), with a text open too
                 (the root and shown-again scripts measure an idle spell),
                 drive's `paint` reads the root's frame there (root/painting.rs, shared with the
                 native window; the page's `automate` answers a painting's bytes), and be-host's
                 `busy` there counts what waits between the root and its host
                 (`Root::apps_unsettled`). With that the chat
                 counterpart passes (`:root-own-memory-web-host-test`, 3 of 3 runs), and the
                 picker's presses no longer need pressing again. `web_host_test` signs in on
                 be-host's own UI and opens a root target's page again under the root; a target
                 with no `root` tests be-host's own UI (`?root=none`). Left: the root's canvases
                 follow its frames, not the host's present; on the page be-host's `busy` does not
                 count an app's step in flight (natively `Server::unsettled` does), which in its
                 worker outlasts the page's frames while it animates, so a settle under a root
                 may answer before an app reacts: a script waits for its target and settles
                 before each press under a root, or a press on a view still moving into place (a
                 picker opening, a dialog) lands beside it; the children a root
                 places get no backdrop of their own (be-host fills each child's laid box with its
                 backdrop under it), only the session's view does; now and then, natively, a
                 field focused in a view an app anchored shows focused in the root's tree only
                 after a later frame (the share test checks it once it typed there).
                 `web_host_test`'s `root` runs a page script under the root once each account
                 signed in (`test.root` names it to the script).
                 `a_child_placed_in_a_popover_shows_above_it` passes under the root
                 (`:root-popover-web-host-test`).
           - 4g7g2d. Built: the root is be-host's default natively. be-host runs be-root unless
             `--root=APP` names another root or `--own-ui` asks for its own UI, which stays
             reachable natively only for the host tests below and goes with `src/ui`; `--root`
             alone is gone. Every host but Android's stages be-root (`:native`, `:dev`, `:apps`,
             which CI ships, and every host test's, `apps.bzl`'s `BASE`), and the host tests'
             code caches are made under the root, on lavapipe. The host tests run under the
             root (`HostTest::start`, `device`; `signed_out` for its onboarding), drawn through
             lavapipe; a counterpart starts under the root directly, its be-host half and the
             be-host test it mirrored gone with their paintings (`restart_as_root`,
             `drawn_device`, `root_device` and `root_with_dev_workspace` with them). Paintings
             that differ from be-host's were accepted as they are. What it fixed on the way:
             - The root names a pane after its app for every view but one it anchored and a
               joined dock's bar (`Embedded::note_bar`, from the docks' `is_bar`, as be-host
               tells them), where it used to leave untitled any view whose frame report held no
               content: a chat in a tab, a beui demo's docked tab bodies.
             - The Left items of 4g7g2a and the palette above: Running Apps, a child's app
               stopping, the menu button, Another server and intercepted taps; not yet the quick
               open's selection or the session window's keyboard. No test makes a child's app
               stop yet, so its toast is untested.
             - Left: a window carried over the desktop's bars passes over them under the root,
               not beneath them as under be-host (4g7e2c's Left).
             - Left: a GPU device lost ends be-host natively, the login session included, now
               that the root is the default (4g7g1's Left: `RootShell::renderer_replaced`).
             - Left: `HostCore::warm_apps` never runs under the root, so no app is compiled
               ahead of its first use.
             - Under the root drive presses only what shows: it cannot reveal a target a scroll
               cuts (guides/running/drive.md), so the tests that press the settings'
               organization scroll to it first (`reach_policies`).
             - Left: the web build keeps be-host's own UI for signing in and where the bundle
               stages no be-root (`?root=none`, 4g7g2c4), and Android, which runs no root, keeps
               it too; `src/ui`, `src/compositor` and `--own-ui` go once both run the root and the
               tests below pass under it.
             - Left: the counterparts keep their `be_root_in_place_of_the_hosts_ui_` names; they
               take the names of the tests they replaced once `src/ui` goes.
             - Left: these host tests still run be-host's own UI (`Options::own_ui`,
               `HostTest::own_ui_device`), each failing under the root as noted.
               - A canvas's own input under the root moves nothing (the wheel, a
                 drag, a pinch, Ctrl+wheel, fit), nor does a child it shows in
                 place take the frame as it should:
                 `a_canvas_pans_with_the_wheel_and_drags_and_zooms_with_ctrl`,
                 `a_checklist_on_a_canvas_works_in_place_and_zooms_with_it`,
                 `a_drag_across_an_empty_map_pans_it`,
                 `a_second_finger_turns_a_pen_stroke_into_a_pinch`,
                 `an_active_child_pans_in_the_frame_its_canvas_pans`,
                 `fit_on_an_active_child_fits_its_content_in_its_view`,
                 `reopening_a_block_keeps_the_view_the_person_moved`,
                 `a_tab_keeps_its_view_through_a_resize`,
                 `a_pan_and_zoom_editor_on_a_canvas_takes_the_frame_in_place_and_pans_with_it`,
                 `a_canvas_in_a_canvas_keeps_to_its_card_and_closes_when_pressed_outside`,
                 `a_menu_from_a_zoomed_out_checklist_on_a_canvas_escapes_its_card_at_full_size`,
                 `a_game_on_a_canvas_takes_its_first_drag_as_a_move_and_hands_its_bars_back`.
               - A canvas's tool bars and zoom bar are not in the root's tree
                 where the tests find them:
                 `a_canvas_tool_bar_dragged_by_its_grip_goes_where_it_is_dropped_and_stays_there`,
                 `a_canvas_tool_bar_popped_out_lifts_out_of_its_window_and_follows_its_grip`,
                 `the_canvas_zoom_bar_floats_at_any_corner_and_stays_there`.
               - The keyboard does not go where be-host sends it: a text's tab
                 clicked or Ctrl+Tabbed to, a session window the Apps panel
                 opens, a text opened from its row on a phone, a settings page
                 opened from its list, a control focused in the Apps panel, and a
                 reopened text's caret. Keeping a child's keyboard ask while the
                 root's palette had the keyboard, and counting an editor's
                 anchored views as its own, was tried and fixed none of them, so
                 it was not kept:
                 `clicking_another_texts_tab_hands_it_the_caret`,
                 `ctrl_tab_between_two_texts_hands_the_caret_to_the_text_shown`,
                 `typing_after_a_new_session_opens_reaches_the_session`,
                 `on_a_phone_a_new_text_opens_from_its_row_with_one_tap_after_back`,
                 `a_setting_opens_from_the_settings_tab_beside_the_files`,
                 `a_settings_page_and_the_settings_list_show_the_same_block_side_by_side`,
                 `a_control_focused_in_the_desktops_apps_panel_reads_as_focused`,
                 `a_text_reopened_after_going_back_or_a_restart_keeps_its_scroll_and_caret`,
                 `a_long_markdown_text_reopens_after_a_restart_at_the_line_it_showed`.
               - On a phone, the stacked editor, Back and the files offline
                 differ:
                 `on_a_phone_an_editor_stacks_over_the_files_with_its_panes_gathered_below_its_stage`,
                 `on_a_phone_back_leaves_each_document_opened_from_the_files`,
                 `on_a_phone_opening_a_document_from_the_files_steps_frame_by_frame_with_presents_late`,
                 `on_a_phone_the_files_show_what_the_device_keeps_after_its_connection_drops`.
               - Presenting a deck shows no playback, and notes typed after
                 adding them do not arrive:
                 `a_presented_slide_takes_clicks_and_leaves_the_keys_to_the_deck`,
                 `presenting_a_deck_again_and_again_adds_no_blocks`,
                 `presenting_a_deck_fills_the_screen_until_escape`,
                 `typing_after_adding_notes_reaches_the_notes`.
               - The desktop's windows: Super+drag on a window's content, a
                 window over a docked tab, and a session's per-tab actions:
                 `a_desktop_window_moves_by_super_drag_and_keeps_its_bar_on_the_screen`,
                 `a_window_over_a_tab_docked_on_the_desktop_draws_above_it`,
                 `a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions`.
               - An editor's block commands under the root (Keep hosting,
                 `instance_heard`), and the known flake beside it:
                 `keep_hosting_outlives_the_editor_until_stop`,
                 `players_carry_on_with_the_next_host_once_the_first_closes_the_world`.
               - The rest, one each: a text shown while its app is held never takes
                 the caret (the keyboard group's Ctrl+Tab Left); the
                 storage page shows no count; the more card does not close on a
                 press beside it; the picker's card and menu are not the same
                 size in the frame that goes back; a new image's creation dialog
                 does not close; a popup a joined demo tab places does not open:
                 `a_text_shown_while_its_app_is_slow_takes_the_caret_once_it_catches_up`,
                 `the_storage_page_says_what_the_server_counts`,
                 `the_more_card_hangs_on_its_tab_and_leaves_the_files_usable`,
                 `going_back_from_the_add_pickers_location_page_draws_the_menu_and_its_card_in_the_same_frame`,
                 `a_new_image_asks_for_its_file_in_the_image_editors_own_dialog`,
                 `a_popup_a_joined_demo_tab_places_over_its_own_window_opens_over_that_tab`.
               - The hunt counterpart's hosting laptop, for Keep hosting; its player runs the root.
           - 4g7g2e. Moving the own-UI tests of 4g7g2d to the root, group by group, fixing
             each gap at its source. Built so far:
             - A keyboard ask naming a joined dock's tab body (a text's own tab in the
               workspace's dock, a session's window on the desktop) moves the keyboard into the
               owning editor's view there. It was dropped: the body is placed in a settle the
               docks do not show it in yet, so it was neither a body nor a shown child
               (`Children::keyboard`, `unresolved_bodies`). It waits for the docks now; a press
               ends it, and it leaves the keyboard alone when the keyboard is already within the
               owning editor, as be-host does. Host test
               `be_root_in_place_of_the_hosts_ui_hands_a_tab_clicked_the_keyboard`.
             - The camera of a pan-and-zoom editor shown with a frame of its own (a canvas in a
               tab, a joined dock's tab holding its content) is the root's (be-sdk-root's
               `camera`; decisions/a_roots_camera_is_the_host_camera_for_its_editors.md): it
               hears the editor's `change-view` (`Embedded::take_view_changes`), takes the
               gestures over its content (the wheel, Ctrl and the wheel, a touchpad pinch, a
               middle or Space drag, the editor's `pan-drag`), keeps a declared fit followed
               until moved, remembers each block's while the root runs, and tells the host the
               view with its scale (`host.place-content`'s new `scale`). A review asked for,
               and it now has: a gesture only over the content less the frame report's
               `floating` (`Embedded::floating`), the pointer read in the window and mapped into
               the camera's layer whichever layer the router delivered to (Ctrl and the wheel
               over a card anchored right), the editor's press cancelled on `pan-drag` (a
               touch's `cancel`; `pointers-cancelled` for the mouse, as be-host's camera and
               hand-off now cancel it too, where they sent `pointer-left`, which left the
               press held in beui), a finger's press tracked
               for `pan-drag`, `capabilities.pan` followed (`host.editor-of`'s new `pan`), a
               `change-view` before the camera shows held as be-host's `HeldChanges` holds it,
               and a block's view remembered when it moves or goes rather than on every settle.
               be-sdk-root's `camera::tests` cover them. These run under the
               root now: `a_canvas_pans_with_the_wheel_and_drags_and_zooms_with_ctrl`,
               `a_checklist_on_a_canvas_works_in_place_and_zooms_with_it`,
               `a_drag_across_an_empty_map_pans_it`, `a_tab_keeps_its_view_through_a_resize`,
               `reopening_a_block_keeps_the_view_the_person_moved` and
               `on_a_phone_an_editor_stacks_over_the_files_with_its_panes_gathered_below_its_stage`.
             Found, not fixed yet:
             - The keyboard (the third group). Built: a window an app's platform placed (its
               views) that loses the keyboard remembers its focus, and one focused again with
               nothing focused in it falls back to its first focusable, as a window the host opens
               does; a focused view that closes tells its window it lost the keyboard
               (be-sdk-beui-platform). Under the root, which tells the tab it leaves before the
               one it enters, a text tab shown again got the keyboard with nothing focused. And
               the root works out where the focus is as be-host's shell does, walking the
               editors' reports from the session's editor inward (`Children::tell_focus`), and
               relays that as its shell's report, which the host makes every editor's
               (`Forwarded::shell_focus`): it relayed the shell's own report alone, so a settings
               list never marked the page shown beside it. Under the root:
               `clicking_another_texts_tab_hands_it_the_caret`,
               `a_setting_opens_from_the_settings_tab_beside_the_files`,
               `a_settings_page_and_the_settings_list_show_the_same_block_side_by_side`.
               Left, still on be-host's own UI:
               - Built since: Ctrl+Tab between two texts. A text tab's body goes as its tab is
                 hidden, taking the focused text with it before its window hears it lost the
                 keyboard, so the window kept nothing and, shown again, focused its first
                 focusable (a ScrollView). A placed window now keeps the focus that goes with its
                 content (`Document::keep_removed_focus`), and gives back the node, or, built
                 anew, the focusable in its place among its focusables (`keep_focus`,
                 `give_back_focus`, `Document::focus_into_nth`, which waits a layout for them).
                 Under the root: `ctrl_tab_between_two_texts_hands_the_caret_to_the_text_shown`
                 (c4e63793's message says the slow text's test runs under the root too; it stays
                 on be-host's own UI, below);
                 its painting differs from be-host's only in the editors pane's grip, drawn as
                 its pane has the keyboard (the text in it has).
               - Built since: a view an ask gives the keyboard hands it on to the child filling
                 it, as be-host's `filling_child` does. The desktop's ask for a new session lands
                 in the workspace's Files tab view, whose view is Files alone; be-host passes it
                 on into Files, where the root kept it, so Tab found nothing to focus
                 (`Pane "Workspace" focused`): it was not Tab between surfaces. The root hands it
                 on now, once the child is placed (`Children::hand_on`,
                 `a_view_an_ask_gives_the_keyboard_hands_it_on_to_the_child_filling_it`). Under
                 the root: `typing_after_a_new_session_opens_reaches_the_session`.
               - `on_a_phone_a_new_text_opens_from_its_row_with_one_tap_after_back` runs under the
                 root now.
               - `a_control_focused_in_the_desktops_apps_panel_reads_as_focused` runs under the
                 root since accessibility actions reach it (`input.act`, 4g7f above), and so does
                 `a_text_reopened_after_going_back_or_a_restart_keeps_its_scroll_and_caret`, which
                 found the caret by focusing the text as a screen reader does.
               - Ctrl+V pastes into an editor the root shows: the root reads the clipboard for
                 the app's screen the key reaches through its own `host.paste`, in the formats
                 that screen's window takes, as it reads one an editor asks for while a screen of
                 it has the keyboard; what it brings reaches that screen only if it still has the
                 keyboard when it lands (`Embedded::paste_shortcut`, `State::paste_into`), and a
                 host that delivers the shortcut itself (a page) hands it over as input. Under
                 the root:
                 `a_long_markdown_text_reopens_after_a_restart_at_the_line_it_showed`,
                 `a_text_shown_by_the_root_takes_ctrl_v_from_the_windows_clipboard`.
               - Tried under the root: `typing_after_adding_notes_reaches_the_notes` times out.
             - On a phone (the fourth group). Built: the system back (drive's `back`, Android's
               back gesture), which the root's router gave only the root's own layer, goes to the
               topmost screen whose window asks for it (`window-requests.handles-back`), unless a
               surface of the root's own that captures presses is over it
               (`Embedding::hand_back`). Under the root:
               `on_a_phone_back_leaves_each_document_opened_from_the_files`,
               `on_a_phone_the_files_show_what_the_device_keeps_after_its_connection_drops`.
             - Presenting (the fifth group). Built: an editor that presents is shown by the
               root over the whole window (its main view asked for at the window's metrics,
               `presented_layers` drawn over the session's), fullscreen (`frame-done.fullscreen`,
               new), with the keyboard; its children hear they are presented
               (`Children::tell_presented`, the host's `presented` through `Forwarded::tell`);
               Escape, intercepted meanwhile, and the system back stop it. Under the root:
               `presenting_a_deck_fills_the_screen_until_escape`,
               `presenting_a_deck_again_and_again_adds_no_blocks`. An editor closed while it
               presents presents no more (`Embedded::close_editor`); no test closes one, since
               nothing under the root closes a deck while it covers the window. The presented slide drew at two thirds of be-host's size: a
               presented canvas (`CanvasPresented`) told no intrinsic size, as the canvas it edits
               and its preview do, so the root handed its view at a scale of 1 (`placed_view`),
               where be-host's instance still held the size its canvas told before it presented.
               It tells its size now; under the root:
               `a_presented_slide_takes_clicks_and_leaves_the_keys_to_the_deck`, its painting the
               same picture as be-host's. Left: a placed child's `keep-fitted` and `fit` reach no
               camera under the root (`Camera::hear_placed`), which a placed canvas with no size
               would need; a presenting editor's own menus and popovers are never drawn, since
               the presentation leaves its views out of the frame.
               `typing_after_adding_notes_reaches_the_notes` is a keyboard ask into the notes tab,
               not presenting: it stays with the keyboard group, on be-host's own UI.
             - The desktop's windows (the sixth group), looked at: Super+drag on a window's
               content does not move it (`a_desktop_window_moves_by_super_drag_and_keeps_its_bar_on_the_screen`);
               a docked tab dragged out to a window never shows as one, a frame waiting on the
               stopped clock (`a_window_over_a_tab_docked_on_the_desktop_draws_above_it`); a
               session's tab's editors menu lacks the canvas's own actions once its painting
               matches (`a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions`).
             - Keep hosting and the one-offs (the last groups), looked at.
               `the_more_card_hangs_on_its_tab_and_leaves_the_files_usable` passes under the root
               now (its painting the same picture). The rest stay on be-host's own UI:
               - drive's commands that name an app reach the root's apps (built): `frame-request`
                 carries `held` and `presents-late`, which be-sdk-root's `Embedded` answers as
                 be-host's runtime does (`set_drive`: what a held app sends is withheld and it
                 counts as settled; a present that comes as its host takes them late is kept for
                 the root's next frame); `frames` and `hold` list the root's apps beside be-host's
                 (be-wasm-root-host's `take_app_steps`, `apps`); `frame-done.owed` became `owes`,
                 what the root owes in words, which be-host's busy list shows; and drive's
                 `--no-settle` `paint` waits for a painting the program has yet to answer
                 (`Program::painting_pending`), which under the root comes a frame later, so the
                 first frame recorded was blank. Under the root:
                 `moving_the_pointer_over_an_empty_part_of_the_workspace_steps_no_other_app`,
                 `on_a_phone_opening_a_document_from_the_files_steps_frame_by_frame_with_presents_late`.
                 `on_a_phone_each_frame_of_opening_a_document_is_the_same_every_run_under_step_on`
                 reaches the opened text a frame sooner under the root. Its caret was off in every
                 recorded frame: a placed window keeps its focus, and the text's carets, while it
                 is without the keyboard, so the blink went on from when the caret last moved,
                 where be-host's own UI built the text anew. A window given the keyboard starts
                 the blink of the carets in it again (`Document::restart_carets_within`;
                 `a_placed_window_given_the_keyboard_again_shows_its_caret_at_once`). Under load it
                 then recorded other frames (`stress --apart`, 6 at a time on 4 cores: 16 of 50),
                 the second still showing the Files pane under the text's bar: the root settled
                 the children its session's editors place before waiting on their apps' frames,
                 and drew with that, so what the workspace placed answering the tap showed in that
                 frame or the next by how soon its app answered on its thread. It settles them again
                 once those frames came (be-root's `session_frame`), as be-host lays out again with
                 its apps' answers in the frame they answer: 0 of 50. On beui-layers the recording
                 under the root shows the text's caret too, and then varies again (24 of 50, 13 of
                 18): the caret shows in the third frame or the fourth. Logged, the text app's
                 frames still come after the root's frame ended while one of its frames is in
                 flight, kept for the next frame under `present late`, so which frame shows them
                 depends on when they come. The lead: a step the app wakes itself for straight
                 after one on the host's frames counts as in flight only once `Worker::poll` has
                 seen the wake (`carrying`), so the stopped clock's settle can start a frame
                 between the two. The test is back on be-host's own UI until that is found.
                 Left:
                 `a_text_shown_while_its_app_is_slow_takes_the_caret_once_it_catches_up`
                 holds the text app now, but the keyboard its Ctrl+Shift+Tab hands One's view
                 before the held app has opened a window for it stays on the workspace's pane
                 (`Pane "Text" focused`) once the app catches up, where be-host passes it on to
                 the window as it opens.
               - An editor's Copy (built): the root relays `shell-message.copy` with
                 `host.tell-shell`, and be-host puts it on the clipboard as it does its own apps'
                 (`Instances::hear_relayed_shell`, `frame::app_clip` from the root's frame).
                 `be3:root`'s own `copy` stays the root's alone. Under the root:
                 `unlinking_a_reference_in_a_text_puts_a_copy_in_its_place`. Left: a format an
                 editor the root embeds offers unrendered pastes as nothing, since
                 `be_host_runtime::render_clip` reaches only be-host's own apps, not a
                 `Forwarded` one. RootShell reads only `copied` and `close` of `host::finish()`'s
                 output: what an app the root embeds asks there (fullscreen, file picks, unsent
                 saves, a paste) is dropped.
               - `players_carry_on_with_the_next_host_once_the_first_closes_the_world` needs
                 `reach_policies` under the root, and then times out further on;
                 `keep_hosting_outlives_the_editor_until_stop`,
                 `the_storage_page_says_what_the_server_counts`,
                 `a_new_image_asks_for_its_file_in_the_image_editors_own_dialog` (once its
                 painting is accepted) and
                 `a_popup_a_joined_demo_tab_places_over_its_own_window_opens_over_that_tab` time
                 out; `going_back_from_the_add_pickers_location_page_draws_the_menu_and_its_card_in_the_same_frame`
                 finds the card not yet at the menu's size in the frame that goes back. Not looked
                 into further.
             - The canvas's own input (the first group of 4g7g2d's list). Built:
               - What a card placed on a canvas asks of a camera (a pan, a zoom about a point
                 of its view, its press on `pan-drag`) moves the nearest camera above it, as
                 be-host's `CameraOwner` routes it (`PlacedPanner`, `Children::placed_editors`),
                 one move at a time until the card laid out with it (`Cameras::awaiting`). A
                 camera's covered layers are read as the settle shows them
                 (`Children::covered_layers`, `Child::shown_layer`), since `Child::layer` catches
                 up only once told; `Children::screens`, which the paintings and hits read,
                 keeps `Child::layer` (reading it there lost a re-entered inner canvas its
                 double-click).
               - Two fingers on a camera's content pinch it, the layer that heard the first
                 hearing it cancelled.
               - The press that promotes a child is replayed in it (be-sdk-root's `handoff`, as
                 be-host's `app_view/handoff.rs`): a press held, or a click ended within half a
                 second, over the child as it is promoted is replayed from where it went down,
                 the mouse moved there first since beui lands a button where the pointer last
                 moved; one still held goes on to it (`Router::hand_down`), its placer hearing it
                 cancelled; the child takes the keyboard as the press would give it. A child
                 that takes the frame hears it once drawn at its new size and, for one handed a
                 view of its world, laid out with another view than it had
                 (`frame-report.laid-view`, new, the view a layout was laid out with). A new
                 press abandons a hand-off still waiting (the tests stop the clock that would
                 end it).
               - be-host's camera and hand-off cancel a mouse press they take over as they did a
                 finger's, rather than sending `pointer-left`, which left it held.
               - A camera keeps the children taking its editor's frame that follow its view
                 (`camera::Follower`) and tells each its place mapped through each move from the
                 view its editor last laid it out with (`frame-report.laid-view`), as be-host's
                 `view_rect` maps it.
               Now under the root: `a_second_finger_turns_a_pen_stroke_into_a_pinch`,
               `a_pan_and_zoom_editor_on_a_canvas_takes_the_frame_in_place_and_pans_with_it`.
               Left, these still running be-host's own UI:
               - A child taking its placer's frame keeps its own moves, so `fit` on it does not
                 fit it: the root hands it its place as its view, where be-host hands it the
                 frame, so a reveal an inner canvas asks for its new text could never be met by
                 moving the canvas under it, and routing it moved the canvas on and on. Handing
                 such a child the frame as its view, as be-host does, is the fix at the source:
                 `fit_on_an_active_child_fits_its_content_in_its_view`.
               - The frame-taking child still moves a frame after the canvas under it, though
                 it is told its mapped place with the camera's move: the view the root's camera
                 hands reaches it through the host a frame later, where be-host's camera sets it
                 before the app lays out: `an_active_child_pans_in_the_frame_its_canvas_pans`.
               - A drag that starts outside an inner canvas that took the frame does not give
                 the frame back: `a_canvas_in_a_canvas_keeps_to_its_card_and_closes_when_pressed_outside`
                 (it now counts the focused pane too). Not found yet why; a click outside does.
               - The game, entered again by a click on a square after Escape, does not take the
                 frame back, or a click away does not hand the canvas its bars back (it varied):
                 `a_game_on_a_canvas_takes_its_first_drag_as_a_move_and_hands_its_bars_back`,
                 whose first drag is a move under the root now and whose paintings differ from
                 be-host's only in the files' row of the open block.
               - The canvas's selection bar shows under a pan-and-zoom editor that took its
                 frame, which be-host hides (seen in that test's painting under the root).
               - A zoomed-out checklist's context menu is full size but stays within its card:
                 `a_menu_from_a_zoomed_out_checklist_on_a_canvas_escapes_its_card_at_full_size`.
                 Not looked into yet.
               - `a_checklist_on_a_canvas_works_in_place_and_zooms_with_it` failed once (its
                 zoom-in moved nothing) and passed run alone.
             - The canvas tool bars and zoom bar (the second group), done: a bar dragged by its
               grip lost its accessibility tree because its layer was hidden a frame while
               carried, so the root's window node left its pane out and the host's tree let its
               nodes go, and its next grafting sent only what changed. The root now grafts whole a
               surface its window's tree left out (`Embedding::describe`). Under the root:
               `a_canvas_tool_bar_dragged_by_its_grip_goes_where_it_is_dropped_and_stays_there`,
               `a_canvas_tool_bar_popped_out_lifts_out_of_its_window_and_follows_its_grip`,
               `the_canvas_zoom_bar_floats_at_any_corner_and_stays_there`.
             - The frame-taking child, measured (the lead recorded before, a 41-point offset, was a
               transient frame: the child's layer and its placer's are composited at one origin).
               Built: its view is its whole place, never clipped (it was `rect ∩ clip`, so once
               the card was partly scrolled off its world moved with the clip); its place, view and
               frame content alike, is mapped through where its placer's camera looks
               (`camera::looking`, `PlaceAsk::shown_placement`) in place of the camera telling
               followers their views. Built since: the view and the content come in one message.
               A screen request carries the view of the world its editor shows
               (`screen-request.view-frame`), from be-host's runtime (its camera's view) and from
               the root alike (`Embedded::set_view`: a placed child's view as be-host's camera
               gives it, on a screen that holds content, and its own camera's), and
               `editor-event.view-changed` and `host.place-content` are gone; a request that
               differs from the last only in its view draws only the editors whose view moved. A
               frame-taking child's moves go to its placer's camera, as be-host's `CameraOwner`
               sends them. The root's own wire cannot send an editor its host opened an event
               (`Wire::event` knows only the root's own editors), which is why a view had to come
               in the request. Under the root:
               `fit_on_an_active_child_fits_its_content_in_its_view`,
               `an_active_child_pans_in_the_frame_its_canvas_pans`; the two canvas-in-a-canvas
               paintings are unchanged.
             - The other groups of 4g7g2d's list (from the keyboard on) are not looked at yet.
           With counterparts (whose paintings need not match be-host's since 4g7g2d): the
           desktop shell, F6 between views, the lock screen on Super+L (4g7g1), the groups
           4g7g2a and 4g7g2b built, and the palette. The test
           ids above are be-host's; be-root gives its controls be-host's ids as each group
           moves. src/ui's own component tests (`ui/tests`,
           `ui/lock/tests`, `ui/keep_changes/tests`, `ui/saving/tests`, `ui/onboarding/tests`,
           `ui/organization/tests`) go with it, their cases covered by be-root's tests.
5. The block stack as an instance the root guest spawns, behind capabilities, building on the
   web's stack worker with a memory of its own, and sending smaller updates.

   Surveyed (December 2026). The stack is already split into a worker and a reader that share
   nothing: the worker (`worker::serve`, an async loop) owns the `Peer`, the replicas and the
   type modules and hands its `Seen` over as postcard updates; the reader (`be_host_stack`'s
   free functions over its copy, `Stack::catch_up`) answers be-host's synchronous reads and
   sends `Command`s as bytes. Natively both run in be-host's process (a `be-host-be` thread with
   a current-thread tokio runtime; `native.rs`); on the web the worker runs in
   `web/be-worker.js`, a worker of be-host's own wasm32-wasip1-threads program with a shared
   memory of its own, joined to the page by a `MessagePort` (`web.rs`'s `ToWorker` and
   `ToPage`). Every `cfg(target_arch = "wasm32")` half of be-block-client, be-host-base and
   be-host-stack is browser code over wasm-bindgen and web-sys, so a wasm32-wasip1 guest,
   which is `wasm32` too, would pick them up and could not load. Files already reach SQLite
   (bundled rusqlite on every target, `unix-none` VFS on WASI) and the object store through
   WASI; randomness through WASI `random_get`; the clock through `be_block_client::Clock`,
   whose real half is tokio's or `setTimeout`. be-server already left be-host
   (`be-host-server` is a test dependency), and local accounts run on `Peer::local`. Type modules
   are pure guests be-block-type-host spawns as be-wasm-host V8 instances or `WebGuest` workers,
   which is what `be3:sandbox`'s `module` source does. Under `--root`, be-host runs the stack
   with its core (`HostCore`) and serves the root `core`, `ask-core`, `make-secret`, `saving`
   (never filled), `block-types`, `find-blocks`, `block-names`, `open-block`, `editor-of` and the
   editor calls (`open-editor`, `forward`, `forwarded`, `tell-shell`, `close-editor`,
   `show-children`, `tell-editor`, `show-panel`, `place-content`, `assign-size`, `dock`), the
   editors through be-host-runtime's `Forwarded` (a relayed `Wire` and an `Instances`, whose
   `BlockStore` reads the stack's copy synchronously).

   The shape (decisions/the_block_stack_instance_serves_its_editors.md): the stack instance is a
   staged guest of be-host's own, flagged as the stack, that runs the worker and the reader on
   one executor, its core (accounts, keys, organizations, sessions) and `Forwarded`'s block
   serving. It exports `be3:stack`, which takes over every block-stack call `be3:root`'s `host`
   has now, with the same shapes, and the root reaches it over the instance's channel rather
   than the host. The root keeps relaying an editor's frames structurally, to the stack now
   rather than the host, so `Wire`'s forwarding stays and only its other end moves; the stack
   keeps every per-app rule. `Seen` never crosses: what crosses is `core-view`, `saving` and
   the editors' frames, whose content is already the block's own operations after a snapshot.

   In sub-steps, each landing on its own with tests:
   - 5a. Capabilities a sandbox instance is granted, natively: `be3:capabilities`
     (`crates/be-wasm-capabilities-api`), served by the host at the instance's own end of its
     channel (the sandbox's worker for it), never through the spawner's steps, so a socket's
     frame wakes the instance without waiting on a root frame. Granted in the spawn's config
     (`grants`), each refused to an instance not granted it, and only the root's sandbox may
     grant (an app's workers get none):
     - `net`: a `socket` resource (WebSocket: `connect(url, headers)`, `send`, `next`) and a
       `request` resource (HTTP: head, then the body as a stream), with any header natively
       (the proxy credential) and any URL, since plugins are trusted
       (decisions/plugins_are_trusted_for_now.md);
     - `timers`: `sleep-until(clock micros)` on the host's frame clock, so drive's stopped and
       hurried clock reach the stack as every guest;
     - files: a WASI preopen of a directory the host names under the data directory (`files`
       grant), so SQLite and the object store keep their synchronous calls, with the data
       directory's lock staying the host's;
     - randomness: WASI `random_get` from the OS, rather than the pure guests' seeded stream.
     Tested with a guest that opens a socket and a request to a local server, sleeps on a
     driven clock and writes a file in its preopen, and is refused each when not granted.
     Built: the WIT is `be3:capabilities` (`net`'s `socket` resource and `fetch`, read whole
     up to a limit, and `timers.sleep-until`); `sandbox.config` gained `grants` (`net`,
     `timers`, `files(name)`), which the root's `Server` gives as its host lets it
     (`Server::set_capabilities`: a `Net` and the directory the files grants are kept in),
     and which no app and no module from bytes is given. be-wasm-host's `capabilities::Capable`
     answers them on the instance's thread, stepping it itself when an answer arrives
     (`HostSteps`, `Event::Ran`); `Net` is be-block-client's `net::Native` natively, over its
     own transport (`transport::native::socket` and `exchange`, which send the guest's headers as
     given, the gateway's credential in place of any of theirs, and answer any status). Timers count on the monotonic clock WASI reads to guests, not yet the
     frame clock, so drive's stopped clock does not reach a granted instance: 5d brings the
     frame clock's time across when the stack needs it. be-host does not yet let its root
     grant anything (5g plugs `Native` and the data directory into the root's `Server`, in
     `src/root.rs`). Tested by be-wasm-sandbox-host's
     `a_granted_instance_reaches_the_network_sleeps_and_keeps_files_without_its_spawner`,
     `an_instance_is_refused_what_it_was_not_granted`,
     `an_app_may_not_grant_its_workers_capabilities` and `a_module_from_bytes_is_granted_nothing`
     (over a loopback `Net`, with `be-wasm-capabilities-testing` as the guest), and
     be-block-client's `net::tests` against servers on this machine.
   - 5b. The same on the web (decisions/a_web_instances_capabilities_are_served_in_its_worker.md):
     the instance's worker serves `net` with the browser's WebSocket and `fetch` and `timers`
     with `setTimeout` on the clock WASI reads, through be-wasm-capabilities-shim, a
     wasm-bindgen module as the gpu shim is, sharing native `Capable`'s frame routing, which
     `guest.js` loads beside a granted instance and the `program` rule binds beside every
     bundle. Files are WASI on OPFS, answered by a files.js worker beside the instance. Tested in
     Chromium as 4d's root is. In slices:
     - 5b1. Built: the capabilities host and `timers`. The routing native `Capable` uses is
       be-wasm-capabilities-host's `Serving`; be-wasm-capabilities-shim answers with it in the
       worker, with `setTimeout` on the clock WASI reads, and the `program` rule binds it beside
       every bundle that has a `bindgen` list. `guest.js` routes the guest's frames through it
       and steps the guest with what it answered (a step it reports as `ran`), and the web
       sandbox grants `timers` and still refuses the rest. Tested in Chromium by
       be-wasm-root-web-testing spawning `be-wasm-capabilities-testing` granted timers: it sleeps,
       and its fetch is denied.
     - 5b2. Built: `net`, WebSocket and `fetch` from the worker (the shim's `net`), a header or
       URL the browser refuses failing as `invalid`, the headers it sets itself dropped,
       `cookies` as the request's credentials, and `Capabilities::net` letting a web host's root
       grant it. Tested in Chromium against the page test's own server (buck/program/browser.mjs
       serves a WebSocket echo at `/echo`): a fetch answered whole, one past its limit, one the
       browser refuses, and a socket's echo.
     - 5b3. Built: files, WASI on OPFS, the granted directory as `/data`, answered by a files.js
       worker of the instance's own (be-host's, which serves be-host's files) that
       be-wasm-guest-host's `WebGuest` starts beside it, through a window of shared memory the
       guest's wasi.js marshals each call through by `FILE_ARGUMENTS`, a read or write longer
       than the window split across calls. Tested in Chromium with the testing guest's `file`,
       `read` from a second instance, and `large` past four windows.
   - 5c. The block client over the capabilities. A rustc cfg for the guest platform
     (`be_guest`, set as `beui_html` is from `buck/constraints:guest`) picks a third backend in
     be-block-client's `transport` and `clock`, over `be3:capabilities`; the browser halves move
     under their own cfg (the web program's). be-block-client builds for the guest. Tested with a
     guest peer, spawned with grants, that signs into a harness server (`be-host-server`) and
     syncs a block another peer then reads.
     Built: `--cfg be_guest` for `buck/constraints:guest`, a guest's dependencies under
     `not(target_feature = "atomics")` (guides/buck2.md); be-block-client's `transport/guest.rs`
     (websockets only, its `Reader` fed by a task of its own so a `next` the connection drops
     loses nothing) and its clock's guest half, sleeping through `timers`. A guest linking SQLite
     is linked standalone, since the base library exports none of `strspn`, `strcspn` and
     `localtime_r`. Tested by be-block-client's `in_a_guest::tests`, which spawns
     `be-block-client-guest-testing` with the network, timers and a directory granted, served by
     `net::Native`: its peer signs in to a be-server on this machine as another device, keeps
     its refs database in `/data`, makes a text block, and a native peer reads its text.
   - 5d. The stack as a guest: be-host-base and be-host-stack build for the guest, the worker on
     the guest's executor in place of tokio's `LocalSet` (only tokio's `sync` stays), its type
     modules spawned through `be3:sandbox` (granted to the stack: compiling none, spawning a
     staged app's type module by id, a `types` source the loader maps to `NAME.wasm` and its
     `NAME.sha256` tag), and the apps it knows handed in its `Start` as the web's are
     (`discovery::Read`). Inside the instance, the reader takes the worker's updates on the same
     executor, as natively. A new crate, `crates/be-host-stack-instance`, is the entry: a staged module with
     `"stack": true` in its manifest (as a root's `"root": true`), exporting `be3:stack`'s
     first calls (`saving`, `core` with accounts only). Tested by a root that spawns it with
     its grants, signs into a harness server, opens a block whose type module the stack spawned,
     and sees `saving` settle. In slices (surveyed: of be-host-base, be-host-stack uses
     `host::{wake, clock, changed}`, `notices`, `host_state` and `platform::http`; their
     browser code is `be-host-stack/src/web.rs` and be-host-base's `platform/{web, http/web,
     browser, utc_offset}.rs`, `panic_guard.rs` and `host/letters_web.rs`):
     - 5d1. be-host-base builds for the guest: one thread's mailboxes and letters (as native's
       on one thread, no page and workers), the UTC offset handed in rather than read, opening
       a link refused until 5f carries it to the root, and a panic guard of the guest's.
       `default_account_server` answers none in a guest until 5d3 hands in the build's
       metadata. Tested by a guest that keeps
       `host.sqlite3` in its `/data` through `HostStateStore` and reads it back after a restart.
       Built: be-host-base's browser halves are `all(target_arch = "wasm32", not(be_guest))`
       and its native ones that suit a guest (letters on one thread, the panic report file)
       `any(not(target_arch = "wasm32"), be_guest)`; `platform/guest.rs` spawns requests on the
       executor, `set_utc_offset` sets what `utc_offset` answers, `SENDS_HEADERS` holds, and a
       guest's `open_link` fails until 5f; `platform::http` has no `send` in a guest, since its
       stack fetches nothing that way. Tested by be-host-base's `in_a_guest::tests` with
       `be-host-stack-guest-testing` (standalone, as SQLite needs).
     - 5d2. be-host-stack's worker as a guest, in two parts:
       - 5d2a. Built: a `guest.rs` platform beside `native.rs` and `web.rs` runs
         `worker::serve` on the guest's executor with its objects and refs in `/data`, beside
         the reader, which takes each update in a task as the worker hands it over. Of the
         stack's `wasm32` halves only the browser's were narrowed (`not(be_guest)`): the page's
         side of the handover, fetching the apps and staged modules by URL. The apps are handed
         in (`discovery::adopt`), and a guest's types run in its own memory for now
         (`types::run_in_process`, as a native test's do). The worker's mark (`seen::HERE`) is
         held by its tasks while they are polled (`seen::scope`), not by the thread it shares
         with the reader, so the reader stays the reader: its edits are numbered and sent as
         natively. The host reads a block's content only through a reader's replica, which
         `hold` opens (`open` alone opens one for editors). Tested by be-host-stack's
         `in_a_guest::tests`: a local account's stack in `be-host-stack-guest-testing` counts on
         a counter block, and another instance on the same directory reads the count; with
         be-host-base's `spawn_request` and `set_utc_offset` exercised there too. A stack stopped
         and started in one guest waits for the stopped worker before it opens `/data`. Left for
         5d3: a guest's `await_flush` answers `None`, so an instance let go of drops edits not
         yet sealed (5d3a's `stop` seals them first, then answers); and nothing locks
         `/data` in a guest (`lock_data_dir` is `Ok(None)` on `wasm32`), so two instances on one
         directory are the spawner's to prevent, as the test does by letting the first go of
         before it spawns the second.
       - 5d2b. Built: its type modules spawned through `be3:sandbox`, replacing
         `run_in_process`. be-block-type-host's guest `sandboxed` source is a `Channel` over an
         `Instance` (a step in flight from the frames sent until the instance's `settled`
         answers, then `Event::Stepped`; the module's own frames as `Event::Ran`; the instance
         let go of with the channel, even mid-step); `types::staged` uses it in a guest, under a
         tag of the module's name and the build id until 5d3a hands in `NAME.sha256`, so
         meanwhile a module rebuilt under the same build id (or none, where the guest reads
         none) would accept a replica state an older one saved. Settledness reaches across the
         grant: `instance.settled` is answered once the instance has nothing left to do, and
         be-wasm-host's `Instance::unsettled` holds while an interface it was granted has work
         left (`Interface::unsettled`, written as each of its steps ends), so a root waiting for
         the stack to settle waits for its type modules' steps. A host hands a
         stack its apps with `discovery::Read::new` and `adopt`; a type module that declares its
         types starts as a block needs it, so a guest waits for `provided`, not `is_known`,
         before it makes one. Tested by be-host-stack's `in_a_guest::tests` (a local account,
         no harness server yet; the counter's own `:module` through
         `be_wasm_sandbox_host::type_module_sandbox`; a stopped stack's type module goes with it)
         and be-wasm-sandbox-host's
         `an_instance_granted_the_sandbox_spawns_type_modules_and_nothing_else` and
         `a_type_module_mid_step_keeps_the_instance_that_spawned_it_unsettled_until_it_goes`.
         While plugins are trusted, a granted sandbox bounds neither the memory a type module
         asks for (`config.memory-limit`) nor how many it spawns. A type module that loops
         forever blocks its channel with no deadline or failure (an existing gap). Left for
         later: `net` and `timers` become granted `Interface`s too, so a policy for untrusted
         plugins hooks one place. The design:
         - The sandbox is a grant like `net` (`grant.sandbox`), answered at the instance's end
           as 5a's capabilities are, so the stack's modules start without its spawner's steps:
           be-wasm-host's `Capable` takes a list of granted interfaces beside its own
           (`capabilities::Interface`: `accepts` a start, `serves` an op, which routes its
           cancels and credits and keeps the parent of a call on its resource, `call`,
           `canceled`, `poll`, `unsettled`, `holds`), and be-wasm-sandbox-host's `Server` is
           one, made per instance from the root's `Capabilities::type_modules`, waking the
           instance through its inbox. It refuses any grant (`TYPE_MODULES_ONLY`).
         - A type module is a pure guest staged beside its app: `source` gains
           `type-module({app, seed})`, which the loader maps to the manifest's `block_types`
           module (`NAME.wasm`) and the sandbox spawns as be-block-type-host's `wasm` does,
           `Host::pure` with the seed, not as an app. An instance granted the sandbox may spawn
           only type modules (as an app's spawns only its workers) and compiles nothing.
         - Its session tag (`NAME.sha256`) comes in the apps the stack is handed: what the root
           hands `discovery::adopt` carries each type module's tag, read where the module is.
         - be-block-type-host gains a guest `Source` over `guest::sandbox::Instance` (a
           `Channel` whose `step` sends and whose `next` task feeds `Event::Ran`), which
           `types::staged` uses in a guest.
     - 5d3. `crates/be-host-stack-instance`, the entry, and `be3:stack`'s first calls (`saving`, `core` with
       accounts), tested by a root that spawns it. In slices:
       - 5d3a. Built: `be3:stack` (`crates/be-wasm-stack-api`, world `stack-instance`) with
         `start` (the account, the staged apps with each type module's session tag, the build's
         metadata, the UTC offset), `stop`, which stops the stack and answers once its worker
         ended having kept what open replicas held (be-host-stack's async `stop_and_wait` in a
         guest), and `saving`, the watch be-host-stack's status answers. `saving-state` and
         `sync-state` are its `types`, which `be3:root` uses until 5g. be-host-stack's
         `instance` serves it in a guest: `Stack` (the calls, and `Stack::step`, which counts
         the watches after each step, since every change to the stack happens in a step of the
         guest's) and `Entry`, the module `crates/be-host-stack-instance` makes, standalone as
         SQLite needs. A guest's type modules run under the tags `start` hands in
         (`types::hand_tags`), no longer the module's name and build id. Tested by be-host-stack's
         `in_a_guest::tests` (be-host-stack-guest-testing serves `Stack` beside its commands): a
         local account's edit is watched going unsaved and back, and an edit made in the step
         a stop arrives, while the counter's type module starts, is kept by the time the stop
         answers. While a stop is under way, `saving` reads as the stack's status does once
         `stop` took the stack (saved), not what the stopping loop still holds; and `stop`
         answers only once `serve` ends, so a type module that never answers holds it: 5g's
         root bounds its wait for it, or stops the instance outright past the bound.
       - 5d3b. Built: `be3:stack`'s `core` (a `core-view` of the accounts, adding one and why
         that failed, the start of `be3:root`'s) and `ask-core` (`add-account`,
         `check-sign-in`, `cancel-sign-in`); `account-row`, `signing-in`, `browser-sign-in`,
         `new-account` and `server-account` moved to its `types`, which `be3:root` uses.
         What be-host's `HostCore` kept of them moved into be-host-stack's `accounts::Book`:
         the saved accounts, adding a local one, signing in at a server (`sign_in`, answered
         through the caller's mailbox and taken in by `answered` and `keep`), forgetting one,
         and the rows and the sign-in as `be3:stack`'s types (`rows`, `signing_in_view`), which
         root/block_stack.rs now shows. HostCore keeps what switching to an account starts,
         reauthenticating, opening the sign-in page and signing out at the server. The code is
         shared, the accounts are not: the instance keeps its own in `/data/accounts.sqlite3` (the
         directory its spawner granted it), apart from be-host's in its data directory, until
         5f hands be-host's over. Opening an account, choosing its organization and listing its
         organizations wait for 5f too. Tested by
         be-host-stack's `the_stacks_instance_lists_the_accounts_the_device_keeps_and_adds_one`.
       - 5d3c. Built: the manifest's `"stack": true` (be-sdk-manifest's `AppManifest::stack`,
         which, as a root's `"root": true`, allows no editors, block types or host components,
         and not both), set by crates/be-host-stack-instance; be-sdk-root's `stack::Stack`,
         which spawns the staged app with its grants (`files("stack")`, timers, the network and
         the sandbox) and speaks `be3:stack` to it over a connection of its own (`start`,
         `saving`, `stop`); and be-wasm-root-host's `Root::with_capabilities`, which lets a root
         grant them (be-wasm-sandbox-host's `Server::set_capabilities`). Tested by
         be-wasm-root-host's `a_root_spawns_the_block_stack_with_its_grants_and_starts_it`:
         be-sdk-root-testing's root spawns and starts it on F6 (`STARTS_STACK`), and it keeps its
         objects in the directory granted. Left for 5g: how the root learns the stack's app id
         (the testing root names it) and the apps and tags it hands `start`, which the host's
         catalog does not carry yet; be-host lets its root grant nothing until then.
     - 5d4. Built: apps compile and spawn modules from bytes (the user's requirement). An
       app's `be3:sandbox` (`Server::for_app`), which spawned only its own app's workers and
       compiled nothing, compiles any pure guest's module from bytes and spawns instances of
       it, which talk to the app over their channels in whatever protocol the two agree on,
       the host knowing nothing of it; natively and on the web, where the same `Server`
       compiles in the page. Bounded: its instances (workers and modules) and compiles under
       way together, at most `WORKERS`, and each instance's memory (`WORKER_MEMORY_LIMIT`,
       natively). Not bounded: the modules it compiled, which stay until it stops, as all
       plugins are trusted for now. Still no grants for an app's instances. An instance granted the
       sandbox (the stack) still compiles nothing (`TYPE_MODULES_ONLY`), nor does an editor
       test's sandbox. Tested by be-wasm-sandbox-host's
       `an_app_spawns_a_module_it_compiled_but_not_another_apps`,
       `an_app_speaks_an_interface_of_its_own_with_a_module_it_compiled` (crates/be-wasm-guest-asking,
       a pure guest that answers the app's `greet` by asking the app `name-of` back, be-wasm-ops
       calls no host knows) and `an_app_s_workers_modules_and_compiles_share_its_bound`, and
       be-wasm-root-web-testing's `an_app_compiles_a_module_and_talks_to_an_instance_of_it` in
       Chromium with the pure echo guest.
   - 5e. The editors served by the stack: `Forwarded`'s block serving and the parts of
     `Instances` it uses (block calls, graph queries, replicas, host services, network, block
     agents, sharing, local ids in checkouts, access) move out of be-host-runtime, which links
     beui, wgpu and V8, into a crate both build on, and `be3:stack` gains `editor-of`,
     `open-editor`, `forward`, `forwarded` and the other editor calls. be-host-runtime's own apps
     keep using it until step 7. Tested with be-host-runtime's
     `a_blocks_editor_a_root_embeds_is_sent_its_content_through_the_root` against the stack
     instance.
     In slices, each landed on its own:
     - 5e1. Moves, with no change in behaviour, into `crates/be-host-blocks` (no beui, wgpu or
       V8), each mechanical so it rebases onto other work in instances.rs:
       - 5e1a. Built: the leaf modules, which hold no `Instances` (`heads`, `members`,
         `published`, `cuts`); be-host-runtime uses them from there.
       - 5e1b. Built: the serving state split out of the structs that also hold the screens,
         by renaming field paths alone, still in be-host-runtime: an instance's blocks (its
         watches and replicas, content links, shows, searches, heads, members, previews, what
         it made, whether it joined, its version and staleness) into `InstanceBlocks`
         (`Instance::blocks`), and the app's (network, block agents, sharing, its id, services,
         fetches, the epoch, owners, early shows, accepted and relayed ops) into `Serving`
         (`Instances::serving`).
       - 5e1c. Built: what the impls in `instances/blocks.rs`, `services.rs` and `network.rs`
         reached besides the block stack became `Serving`'s or was asked through a trait, still
         in be-host-runtime: `Serving::blocks` holds each instance's `InstanceBlocks` with its
         role, `Serving::mail` is a `host::Desk<Serving>`, and `ServingHost` covers what stays
         outside.
       - 5e1d. Built: be-host-blocks' `serving` module holds `Serving`, `InstanceBlocks`,
         `ServingHost`, `InstanceRole` and `EditorBlock` (which be-host-runtime re-exports),
         and the impls (`serving/blocks.rs`, `services.rs`, `network.rs`). Each call that reaches
         the host takes it as `&mut impl ServingHost`; the dispatcher's `BlockStore` is a
         `Store` of the `Serving` and the host. be-host-runtime keeps `Outside`, its
         `ServingHost` (the shell, its phone layout, the instances gone, emitting their events,
         picking and saving a file, opening a link), and `Instances` hands each call on
         (`instances/serving.rs`). An instance's role is held once, in its `InstanceBlocks`
         (`Serving::role`).
     - 5e2. `be3:stack`'s editor calls, served from be-host-blocks in the stack's instance.
       `Forwarded` serves them now, over far more of `Instances` than `Serving`: an instance's
       opening and what it defers until it opens, what it was last told (`reported_*`),
       `next_screens`' openings, `shell_call` and `debug_call`, the published interfaces,
       dialogs, artifacts and creations, web views and `translate`, much of it in beui's
       geometry though a forwarded instance has no screen. In slices, each landed on its own:
       - 5e2a. The part of `Instances` a forwarded instance needs, all but its screens, splits
         into a part with no beui (no beui geometry either: be-host-blocks' own plain types
         or the protocol's, converted where `Instances` meets it) and moves into be-host-blocks
         beside `Serving`; `Instances` keeps the screens, input, children, anchored views and
         presence. Likely several commits.
         - 5e2a1. Built: what an instance keeps apart from its screens and its blocks (whether
           it opened and what waits for it to, what it was last told, its dialog, artifact,
           pick, menus and renders, the interfaces it watches) is be-host-blocks'
           `InstanceState` (with `ArtifactState` and `Focus`), held as `Instance::state`, by
           renaming field paths alone.
         - 5e2a2. Built: `InstanceState` is `Serving`'s, held in each instance's
           `InstanceBlocks` (`InstanceBlocks::state`) in place of `Instance::state`.
         - 5e2a3. Built: what a pass opens an instance with and tells it (its opening, what
           waited for it, editable, members, hosting and host channel, its watches' answers, the
           focus, presenting and the published interfaces) is `Serving::tell`, handed what only
           the screens know (`Telling`); `ServingHost` gains what the opening reads of the host
           (`picker`, `export_request`, `page_origin`, `host_draws_palette`, `hosting`).
         - 5e2a4. Built: what an instance tells the shell that the host keeps of it apart from its
           screens (its dialog's dismissal and answer, its card, its pick and its artifact's
           description, failure and draft) is `Serving::shell_message`, which hands back the
           rest to `Instances`.
         - 5e2a5. Built: what an instance did that the host acts on is one `ServingHost::emit` of
           a `ServedEvent` (opening a block, a command, its artifact watches, its details, menu,
           leaving, view change, focus, its children's dismissal, closing and commits, a drag),
           which `Outside` maps to `InstanceEvent` and docks; copying, pasting and reporting a
           failure are `ServingHost` calls; `Serving::shell_message` takes all but the screens'
           messages.
         - 5e2a6. Built in part: what reads and changes an instance's `InstanceState` alone (its
           dialog, card, pick, artifact, menu pick, renders and presence, the published
           interfaces it watches and calls, whether it opened or awaits content) and the answers
           it gives the host (`answered`, raising `ServedEvent::Created`, `ArtifactOutcome` and
           `Rendered`) are `Serving`'s; `Instances` hands each on. Then the person's focus and
           what the host publishes (`Serving::set_focus`, `publish`), the web views an instance
           asked for, `show_dialog`, `commit_creation`, `reveal` and `debug_call` (raising
           `ServedEvent::SimulateAccess`). Left for 5e2b: the children's statuses a root reports
           (`HostChildStatus`), and an instance's view and size (`set_view`, `resized`).
       - 5e2b. `Forwarded` (the relayed `Wire` and that part) moves into be-host-blocks.
         - 5e2b1. Built: the children's statuses a root reports (`HostChildStatus`,
           `report_statuses`, `Serving::set_forwarded_statuses`) and an instance's view and size
           (`EditorView`, `Serving::set_view`, `resized`, told in `Serving::tell`) are
           be-host-blocks', in `be_lib_geometry`'s types; be-host names them from there.
         - 5e2b2. Built: the app's pass over its instances is `Serving::pass` (what the stack
           changed, the block types with the programs' editors, an editor whose access crossed
           Join opening again as the other kind, each instance's wants, opening and telling),
           asking the screens (`Screens`) what only they know, and an app's restart is
           `Serving::reopen`; `Serving` holds the device, the block types (`AppCatalog`), the
           waiting messages, the instances gone, the shell and its phone layout, so
           `ServingHost` keeps only `ask_phone_layout` of the last.
         - 5e2b3. Built: `Forwarded` drives a `Serving` alone (no `Instances`), its screens
           `NoScreens`: `Serving` takes an instance in and closes it (`take_in`, `close`,
           `let_go_all`, raising `ServedEvent::Closed`), translates its block ids, hears what a
           root relays of its dialogs and fails its web views; the count of instances that came
           and went (`roles_revision`) is be-host-blocks'; whether an instance presents, as it
           says and as its placer has it (`presenting`, `presented`), is its `InstanceState`, so
           a root's `presenting-changed` and what it relays of a `present` reach it there.
         - 5e2b4. Built: `Forwarded<H: ServingHost>` is be-host-blocks', asking its host for
           presence and the person's focus (`ServingHost::presence_wanted`, `focus`, `set_focus`)
           and withdrawing a keyboard ask as `ServedEvent::KeyboardWithdrawn`;
           be-host-runtime's `Forwarded` is it over `Outside`.
         - Left: an app a root embeds plays no audio, which an app of be-host's own does
           (`shell-message.play-audio`): a root is to relay its editors' PlayAudio to the host,
           as it relays a copy, where `Forwarded::shell` now answers and drops it.
       - 5e2c. Built: be-wasm-stack-api's `stack.wit` gains `editor-of`, `open-editor`,
         `forward`, `forwarded` and the other editor calls, the shapes of `be3:root`'s host
         calls, whose types `be3:root` now uses from `be3:stack/types`. The stack's instance
         answers `editor-of` and `open-editor` with why it opens no editor and drops the rest
         (`the_stacks_instance_says_why_it_opens_no_editor_yet`).
       - 5e2d. Built: the stack's instance serves them through that `Forwarded`: be-host-stack's
         `instance::Stack` takes its editor calls from an `Editors` (be-host-stack cannot link
         be-host-blocks, which builds on it), which be-host-blocks' `StackEditors` implements
         with a `Forwarded` for each of the root's instances, reaching only the person's focus of
         a host (`InstanceHost`); crates/be-host-stack-instance's `Entry` puts them together. The
         apps' catalog and the editor a block opens in are be-host-blocks' (`AppCatalog::of`,
         `apps::editor_app`), which be-host's registry uses too; an editor's fetch fails in a
         guest (be-host-base's `http::guest`). Tested by be-host-stack's
         `a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_through_the_root`.
         - Left: the stack's instance opens no dialogs (pickers, renames, Exports, creations,
           artifact settings), words no statuses of the children its editors place
           (`show-children`, be-host's `child_status`), drops what its editors raise
           (`ServedEvent`: opening a block, commands, details, menus) and what they copy, and
           says nothing to the root of an instance that broke the app protocol (be-host stops
           it); each reaches the root through `be3:stack` once the root talks to the stack (5g).
         - Left: the stack's instance ignores presence: `InstanceHost` drops `want_presence`
           and answers `presence_wanted` with false (`stack_editors.rs`), so its editors open
           unseen by their blocks' others, as `Forwarded::open` asks otherwise, until the root
           tells one it shows again (`editor-event.presence`), and forget it as their app
           restarts.
   - 5f. The core in the stack: what `HostCore` keeps of the block stack (accounts and sign-in,
     the keys and recovery, organizations, sessions, invitations, contacts, share links, the
     unsent edits, agents) and `root/block_stack.rs`'s `view`, `commands` and secrets move into
     a crate the stack links, so `be3:stack` answers all of `core`, `ask-core` and
     `make-secret`. be-host's accounts (its `host.sqlite3`, which 5d3b's `accounts::Book`
     reads) are handed over to the instance's `/data`, which keeps them from then on. The host-applied settings (input remaps, displays, the device profile) and
     what the stack shows (notices, notifications, push tokens, opening a URL) cross from the
     stack to the root and on to the host's own capabilities, since the host no longer reads
     the stack.
     In slices, each landed on its own, the first ones mechanical so they rebase onto other
     work in be-host's main.rs:
     - 5f1. Built: in be-host, `HostCore`'s block-stack state (the accounts and signing in,
       the organizations and joining one, re-authenticating, invitations, members, agents,
       contacts, share links, the keys and identity, leaving a block and pairing) is a struct of
       its own, `HostCore::stack` (`StackState`), by renaming field paths alone.
     - 5f2. Built: the `UiCommand`s that only that part does are done by its own `command`
       (`StackState::command`, 37 of them); the requests and answers of accounts,
       organizations, invitations, keys and re-authenticating, and the stack's part of opening
       an organization and switching accounts, are `StackState`'s, with the organizations'
       cache, the dev workspace and `resumed`. Its letters come to a desk of its own
       (`stack_desk`, `stack_request`), so its code names nothing of `HostCore`. What it asks of
       the host is a `StackEvent`, not a trait the host implements, since the host holds the
       state while it asks: an organization opened or an account switched (what the host held
       for the one before goes), a local account added, a sign-in page to open, an account to
       sign out at its server (the device's push registration, the platform's); which
       `HostCore::hear_stack` does after each command, each wrapped call and each delivery of
       the stack's desk. The window's close and the sessions and profiles of
       `RootSettings` stay the host's: no command of the stack's state reaches them.
       - Built: be-host-base's host state is two files. The stack's, `accounts.sqlite3`
         (`AccountStore`, `StackState::store`), keeps the saved accounts and the one open, each
         account's last organization and identity secret, the device's client id, and the push
         receiver's keys, endpoint and the pushes shown; the host's, `host.sqlite3`
         (`HostStateStore`, `HostCore::host_state`), keeps the apps in use, the display modes
         tried and the input, display and remapper settings. The stack's instance keeps its own
         `/data/accounts.sqlite3`.
     - 5f3. It moves into a crate with no beui, wgpu or V8 that the stack's instance links,
       with `root/block_stack.rs`'s `view`, `commands` and secrets; be-host under `--root` and
       be-host's own UI use it from there.
       - Built: `crates/be-host-core` holds `StackState`, `StackEvent`, its desk and requests,
         joining and the organizations' requests, re-authenticating, the state of contacts,
         invitations, members and share links, the organizations' cache, the account form and
         the secrets a root asks for (`secrets::Secrets`). be-host keeps what shows the state
         (`stack_views`, a root's areas), the `UiCommand`s it hands the state
         (`stack_command`) and what it does when the state asks (`hear_stack`); none of those
         is in the crate, which holds no `ui` type and no `be3:root` area, by construction.
       - `root/block_stack.rs`'s `view` and `commands`, which read be-host's own view of the
         core (`HostCore::view`) and sent `UiCommand`s, moved in 5f4b.
     - 5f4. `be3:stack`'s `core-view`, `core-command` and `make-secret` take `be3:root`'s shapes,
       defined in `be3:stack/types` as 5e2c did the editor calls', and the stack's instance
       answers them from that crate. In slices:
       - 5f4a. The core's types (`core-view` and its areas, `core-command`, `secret-command`,
         `core-secret`) move from `be3:root`'s `host` into `be3:stack/types`, which `be3:root`
         uses, replacing `be3:stack`'s own smaller `core-view` and `core-command`; `be3:stack`
         gains `make-secret`. What only the host knows stays in `be3:root`, which the stack's
         instance could not answer once the root spawns it (5g): its `host-view` holds the
         stack's `core-view` (`stack`) beside the host's failure, whether the person is choosing
         a session, the sessions and profiles (the host's settings), the discard it asks about,
         the blocks it hosts, the block it shows (`showing`, the host's as the sessions are),
         its About and whether it can close; its `ask-host` takes the host's own commands
         (`host-command`: the theme, the sessions and profiles, switching organization and the
         discard it asks about, stopping hosting, restarting, deleting the database, quitting,
         closing, the inspector, and opening the sign-in page until 5f5 has the stack ask the
         root to open pages). `core-wait` loses `session` and `failure`, the host's waits. The
         stack's instance answers what its `accounts::Book` knows, as before, and no secret yet.
       - 5f4b. be-host-core answers them from `StackState`, with no host inputs: the core's
         view (`StackState::core_view`) and its commands (`StackState::core_command`), which
         `stack_command` shares; root/block_stack.rs adds the host's view beside it and does
         `ask-host` as be-host's own UI's `UiCommand`s.
         - Built: `core_view.rs` and `core_command.rs` in be-host-core. The areas of contacts,
           invitations, members and share links are their state's `root_area`.
           `StackState::waits_for` is what `HostCore::view`'s screen waits for too, after the
           host's failure and before choosing a session. The stack's commands are `StackState`
           methods that `stack_command` calls as well.
       - 5f4c. The stack's instance answers `core`, `ask-core` and `make-secret` from
         be-host-core's `StackState`, handed in as `Editors` is (be-host-stack cannot link
         be-host-core), in place of its `accounts::Book`. A test has `make-secret` through the
         instance make a secret, hand it over and let go of it.
         - Built: be-host-stack's `instance::Core`, which `Stack::new` takes an opener of, and
           be-host-core's `instance::InstanceCore` (`StackState::open` over `/data`'s accounts
           and refs database, with `secrets::Secrets`). The instance signs out at the server an
           account it forgets; what the state asks the host beyond that (letting go of an
           organization's, opening the sign-in page) waits for 5g and 5f5. A local account it
           adds it opens, as be-host does.
       - Handing be-host's accounts to the instance is 5g's: before it, be-host's `StackState`
         keeps `accounts.sqlite3` open, so the instance holding it too would make two writers.
     - 5f5. The host-applied settings and what the stack shows cross from the stack to the
       root and on to the host's own capabilities. In slices:
       - 5f5a. Opening a page. `be3:root`'s host gains `open-page`, which the host does with
         its own capability, opening none in a login session, whose own sign-in shows its
         page (`login_session_mode`, as `HostCore::hear_stack` does). The root's Open browser
         asks it with the sign-in's page from `signing-in`, so `host-command`'s
         `open-sign-in-page` and `StackState::open_login_browser` go: `open_login_browser`
         opened the page itself, ignoring a login session. `be3:stack` gains `pages`, the
         pages the stack asks to open (`StackEvent::SignInPage` in the instance), taken as
         `forwarded` is, which the root relays to `open-page` once it talks to the stack (5g).
         - Built: `Root::take_pages` and be-host's `HostCore::open_page`, which its own Open
           browser, `hear_stack`'s `SignInPage` and the root's `open-page` share; the
           instance's `Core::pages`, filled from `SignInPage`.
       - 5f5b. The stack's notices (be-host-base's `notices`: what failed, what was refused, a
         link offered) cross as a `be3:stack` watch beside the host's own, which the root shows
         with them and answers through the stack.
         - Built: one `notice` (`be3:stack/types`: id, message, failure, report, link), which
           `be3:stack`'s `notices` and `be3:root`'s host's `notices` both serve, each with a
           `dismiss-notice`. The root copies a report and opens a link with its own host
           (`host.copy`, `host.open-page`), either ending the notice, so `answer-notice` and
           its actions went. `open-page` opens the sign-in's page as before and any other as
           an app's link. The instance serves be-host-base's notices in its guest, and its core
           dismisses an account's notice on the server (`Core::dismiss_notice`). The root shows
           the stack's notices beside the host's once it talks to the stack (5g).
       - 5f5c. What the stack notifies the person of (a chat's messages, mentions) and the push
         registration it keeps (`device_push`) cross to the root, which hands them to the
         host's notifications and push capabilities.
         - Built: the stack notifies only through pushes (guides/chat.md, "Notifications"),
           so what crosses is the push calls be-host's `web_push` makes of the stack:
           `be3:stack`'s `push-key`, `register-push`, `unregister-push` and `open-push` (by the
           stack's own clock), which answers the notification to show (`shown-notification`) as
           `device_push::named_by_stack` names it, shared with `web_push` and the receiver.
           The root relays the host's push subscription and the pushes it receives to them
           once it talks to the stack (5g), and the host shows the notification; Android's
           receiver, which opens a push with no stack running, is 5i's.
       - 5f5d. The settings the host applies itself (input, displays, the theme; `SettingsSync`)
         cross as `be3:stack` watches of the settings the stack holds, which the root hands to
         the host to apply, and what the host kept or reverted goes back as edits. In slices:
         - 5f5d1. Built: a write the host makes of a layer is data, `LayerWrite { base, wanted }`
           (the content the write lands on and the content wanted, made through
           `SettingsSync::landing`, which gives a layer's content, the other's while only that
           is read, or the settings applied while neither is), in place of a closure made again
           from the layer each time; it is written as `live.changes_to(merged)`, `merged` being
           `Document::merged_toward(base, live, wanted)` over whatever the layer holds then. The
           display guard's keep and revert and `cycle_theme` make them. Each layer's outbox
           sends its writes over what the block holds (`Outbox::held`: the content read, with
           what was sent since), never over the host's own view of the layer, and only once the
           block is read. With nothing read, which layer keeps a setting on this device is read
           from an empty this-device layer, so such a setting is written to `EveryDevice`; and a
           write queued for a layer with no block goes to the other once the layers are read.
           A write sent again, after the stack restarted or a revision did not hold it, carries
           its change over whatever the block holds then, so it can overwrite another device's
           later write to the same field. So
           that a field written beside another stays, a screen's and a pointer's settings are a
           map apiece (`DisplaySettings::screen_modes` and the rest,
           `InputSettings::pointer_speeds` and the rest), since a map entry is written whole;
           plans/deferred/backlog.md has the general fix.
         - 5f5d2. Built: holding the layer blocks, layering them and the outbox of writes are
           be-host-core's `HeldSettings<R>` (`held_settings.rs`, with `LayerWrite` and
           `Landing`), be-host's `SettingsSync` keeping only applying and the last value applied
           in `host_state`, which the seat reads before anyone signs in. A commit now saves the
           settings on the device after sending the writes, not before. `HeldSettings` reads
           and writes its blocks through `LayerBlocks` (`over`; the host's stack by default).
         - 5f5d3. Built: `be3:stack` serves the held settings and takes the host's writes, the
           instance answering them; the host names the layer blocks (`hold-settings`) until
           `RootSettings` moves to the stack with the sessions and profiles, which 5g does, so
           5g removes `hold-settings`. `held-settings(kind, seen)` watches each layer's content
           (`held-layers`, each a document's encoding of the kind, none until every layer is
           read), which the host layers itself; `write-settings` takes `LayerWrite`s as
           `settings-write { layer, base, wanted }`, refusing the whole call if any does not
           decode. A named block whose content is not of the kind's type is never read, so it
           is sent nothing. The kind is `settings-kind` (display, input). be-host-stack's `instance::Settings`, which `Stack::new` takes beside
           `Editors`, needs no account, and be-host-core's `instance::InstanceSettings` holds a
           `HeldSettings` of each kind over a `ChangeWatch`, encoding them again only when they
           change, since an encoding's object ids are new each time. The root relays them
           between the stack and the host from 5g, as it does the notices.
   - 5g. The root spawns the stack: be-root spawns `be-host-stack-instance` at start with its grants and talks
     `be3:stack` to it, telling it of each instance that stopped (`let-go`); `be3:root` loses the
     calls `be3:stack` took; be-host under `--root` runs
     no block stack, no `HostCore` core and no `Forwarded`, and keeps only the data directory's
     lock and the capabilities. drive's `synced` and `offline` reach the stack through the root.
     decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md is rewritten as
     the stack serving them. The host tests under the root pass unchanged. This touches
     be-host's `src/root*.rs` and its host tests, so it waits for the root to be the default
     (4g7g2). The web's `?root=` spawns the same instance in a worker (5b) in place of
     `be-worker.js`'s stack. Since be-host's stack and the instance cannot both write the
     accounts, the switch (5g6) lands at once; what can come before it does. In slices:
     - 5g1. Built: one way in be-sdk-root for what the root asks of the stack,
       `stack::Reach`, through its host's `be3:root` calls (`Reach::Host`, the default) or the
       instance it spawned (`Reach::Instance`), set with `reach_through`. `saving`, `ask-core`,
       `make-secret` and the editor calls go through it, each started and sent as it is made
       so calls keep their order and an answer that comes before it is awaited is kept, and an
       app the root lets go of is let go of in the stack too (`let-go`, told without waiting,
       which the host hears of itself). A `Stack` call dropped unanswered, awaited or not, is
       cancelled, as a host call is; outside an executor's step (`be_wasm_ops::guest::stepping`)
       what is called goes with the next send. `reach_through` is set once, before any call. be-sdk-root-testing's root adds an account through the
       instance once it started it, which the instance keeps in its own directory. The core
       view and the notices differ in shape between the two (`host-view` wraps `core-view`,
       and the host's notices include the stack's), so they are 5g2's.
     - 5g2. Built: what the root does with the stack beyond relaying, on `Reach::Instance`,
       whose watches through the host never answer (the host carries them in its own calls).
       be-root's `reach_instance(stack)` sets `reach_through` and starts, per instance and
       each from `seen = 0`, the watches of it: its `core-view`, shown in place of
       `host-view.stack`; its notices, beside the host's, numbered from `STACK_NOTICES`
       (1 << 62) so `dismiss-notice` goes to whichever showed one; its `sign-in-pages`, opened
       through `open-page` as sign-in pages (the web reaches no instance until 5g5); and
       be-sdk-root's `stack::relay_settings(stack)` for the host-applied settings:
       `be3:root`'s `settings-blocks` (the layer blocks the host names) to `hold-settings`,
       each kind's `held-settings` to `apply-settings`. `reach_through` lets go of the
       instance reached before: its calls fail as though it stopped, so its watches end, and a
       watch waiting on the host holds it only weakly (`WeakStack::unless_gone`), so it is
       dropped once the root lets go of its own handles. A stack spawned again is reached by
       calling `reach_instance` again. `relay_settings_writes(refused)`, started once at
       start, relays `settings-writes` to the instance reached when they come
       (`write-settings`); a write it refused or that reached none (the instance gone, or the
       host, which writes its own) is said through `refused`, a failure toast of the root's
       own, not dropped. be-host serves `settings-blocks` from its `SettingsSync`s' blocks and
       applies `apply-settings` as it applies what its own stack holds
       (`SettingsSync::apply_held`); it hands no writes until 5g6. be-sdk-root-testing's root
       runs all but the sign-in pages through the instance in be-wasm-root-host's
       `a_root_spawns_the_block_stack_with_its_grants_and_starts_it`, with a live instance
       spawned again (`RESPAWNS_STACK`: the one before dropped, the new one's settings
       applied) and a write once its instance is gone (`LOSES_STACK`).
     - 5g3. Built: the accounts' hand-over as described below, be-host-base's
       `host_state::hand_over_accounts(data, stack) -> HandOver` (`Moved`, `Kept` or
       `Nothing`), tested in `host_state::tests` (a log's accounts moved in one file, a stack
       directory's own accounts kept, a move a crash cut short finished) and called from 5g6.
     - 5g4. Before the switch, what be-host under `--root` still reads of its own stack moves
       into the stack's instance, each behind `Reach` (still `Reach::Host` in production) and
       tested through be-sdk-root-testing's root against the instance, as 5g2 was. In slices,
       each on its own branch stacked on the one before:
       - 5g4a. Built: the instance starts its own block stack. `start` loses `account` and
         gains `dev_workspace`; from `start` until `stop` be-host-core's `InstanceCore` runs
         the block stack for the account and organization open (`run`: none while signed out,
         with no organization open or locked, the organizations listed meanwhile; stopped as
         another opens), so the account's token and identity stay in the instance.
         `StackState::open_dev_workspace`, `stack_config` and `publish_open` are shared with
         be-host's frame. The instance's core steps inside its executor, and a letter posted
         between steps wakes it (`instance::Stack::executor(wake)`). be-sdk-root-testing's root
         adds a local account and opens its organization through the instance.
       - 5g4b. Built: sessions and profiles in the stack. `RootSettings` is be-host-core's,
         held by `StackState` with `choosing_session`, the profile just set up, the client id
         and `showing`, the session's block once listed (`StackState::ensure_session`, which
         be-host's frame and `InstanceCore::run` both call). `core-view` gains
         `choosing_session`, `sessions` and `showing`, and `core-command` the session and
         profile commands, which `host-view` and `host-command` lose. `start` gains the
         device's class, which a profile the instance makes for it takes. Switching
         organization and its discard stay the host's until 5g6, as Close's discard is.
         be-sdk-root-testing's root waits for the instance to show a session it made.
       - 5g4c. The block reads into `be3:stack`, a commit each:
         - Built: `block-names`, answered from the graph's metadata.
         - Built: `block-types`. The catalog is the stack's and the host's: `be3:stack`'s
           `block-types` watch carries the apps staged (`found-app`), their block types,
           templates and editors (be-host-blocks' `AppCatalog`, through `Editors::block_types`)
           and the debug templates; `be3:root`'s `host.program-editors` watch carries the
           editors of the programs the host lists, which the root adds to it before telling
           its apps. `host.block-types` carries be-host's own stack's catalog, without the
           program editors, for `Reach::Host` until 5g6 removes it.
         - Built: `find-blocks` and `open-block`. Quick open's search is be-host-blocks'
           (`quick_open`), which be-host's palette and the instance's `StackEditors` share;
           the instance asks the search index each step until it answers (`Ask::Find`).
           `open-block` routes as be-host does (be-host-blocks' `placing::handler`, from the
           editors the root names in `show-children` and those whose manifests accept show
           requests, else the editor showing the session's block) and tells the place opened
           at once its editor opens (`reveals`, moved from be-host). be-root's palette reaches
           both through `Reach`.
         - Built: the thumbnails. `be3:stack`'s `thumbnail` and `keep-thumbnail` read and
           write a block's thumbnail; the pixels stay the root host's, since they need its
           sandbox: `be3:root`'s `offer-thumbnail` offers a read's picture to the placer (or
           answers Live where pictures pass between no instances), `keep-picture` reads a
           render's frame back, offers it and answers its PNG, and `forget-thumbnail` stays as
           it is. `host.thumbnail` and `host.keep-thumbnail` stay for `Reach::Host` until 5g6.
       - 5g4d. What editors raise (`open-block`, shell dialogs, artifact watches), which the
         instance's `Forwarded` hears, as `be3:stack` watches in place of the host's.
         - Built, 5g4d1: what the instance acts on itself. `StackEditors` takes what its
           editors raise (`InstanceHost::emit`) and acts on it each step, as be-host acts on a
           root's editors': a block one opens goes to the editor that handles show requests
           (`show_block`, shared with `open-block`); a share, export or history dialog shows in
           the session's shell, the editor of `Core::showing` (`Forwarded::set_shell`); undo
           and redo go to the stack where the account may edit the block; leaving one is asked
           of the person (`Core::ask_to_leave`, `core-view`'s `leaving`).
         - 5g4d2: closing an editor (`close-editor` from an editor). Under be-host's `--root`
           it did nothing (be-host acts on a root's editors' actions for no editor, so neither
           of `CloseEditor`'s cases matched). Built: an editor closing itself that is not the
           session's is asked about by the editor that handles dialogs around its placer
           (`ShellDialog::Close`, `RaisedTargets::ask_to_close`), as be-host asks for its own
           (`close_itself`). The session's editor closing itself and the shell or a placer
           closing another's editor need the root to hear them; 5g6 routes them.
         - Built, 5g4d3a: artifacts' shared part. be-host-blocks' `artifacts` keeps what
           editors watch (`Artifacts`: the watches, the editors closed since, the blocks
           watched), a session of each (`ArtifactSession<C>`, polled with what its host
           reaches), their states (`state_of`), and Regenerate, Unlink and stored settings on
           the block's `ARTIFACT` metadata; be-host's `AppArtifact` is such a session, its
           settings dialog be-host's own (`ArtifactSettings`).
         - Built, 5g4d3b: the instance's sessions. `StackEditors` keeps `Artifacts` of
           `instance_host::InstanceArtifact`, from what its editors watch (`artifact-watch`,
           let go of as they close): each session wants its exporter (the source type's
           default editor declaring that exporter, `artifacts::artifact_editor`) run as a
           headless editor (`headless-role.exporter`), which the root opens as an artifact
           editor of its app (`Forwarded::open_artifact`); it polls what the exporter says it
           makes (`Forwarded::artifact_description`, `artifact_failure`), hands on new settings
           and making it again (`Forwarded::artifact_settings`, `regenerate_artifact`, through
           the shared `Serving`, which be-host's runtime uses too), takes the exporter's
           outcome, and is failed by a failed app (`headless-failed`). The states go to the
           watching editors (`set_artifact_states`); Regenerate and Unlink from an editor act on
           them. An exporter whose session goes is wanted no more.
         - Built: `simulate-access`. The access a block is simulated at moved out of
           be-host's editor layer into the stack (`be_host_stack::simulate_access`), which
           `access` answers at most, capping every gate that reads it (editors attached
           editable, hosting, joining), and announces as a graph and stale change; the shared
           `Serving` sets it as it hears the debug call, so be-host's editors, a root's and the instance's
           see it alike, and `ServedEvent::SimulateAccess` and its `EditorAction` went.
       - 5g4e. Host components: the instance says which blocks this device hosts, and the
         headless editors it wants run, on one `be3:stack` watch (`headless(seen)`): each host
         component, and each artifact's exporter (5g4d3b). The root spawns each as an app,
         opens it, and lets go of what drops out of the list; the instance serves it. Keep
         hosting and stop hosting go to the instance. One slice, split if it grows past a
         reviewable size.
         - Built, 5g4e1: the state machine of host components (`Hosts`, `HostedTypes`) moved
           from be-host into be-host-blocks' `hosting`, run through a `HostRunner` (the blocks
           edited here and the components that run, opening, closing, telling the editors
           whether this device hosts a block): be-host's is its runtime (`hosting::Runtime`),
           the instance's is to ask the root through `headless`. Its unit test covers only a
           block the account may not edit: with no stack fixture that lists a block as this
           device's to host, a component's start (Starting to Ready), a failed open and one
           ended by a crash are covered by the host tests alone (keep hosting, the players).
         - Built, 5g4e2: the stack's side. `be3:stack` gains `headless(seen)`, the editors it
           wants run with no view (`headless-editor`: a key, the app, and its role, a host
           component of a block for now), and `open-headless(instance, key)`, which opens one
           in an app the root spawned, as `open-editor` does. `core-view.hosting` and
           `core-command.stop-hosting` carry the blocks kept hosting, which
           `host-view.hosting` and `host-command.stop-hosting` carry for `Reach::Host` until
           5g6. The instance's `StackEditors` runs the shared `Hosts` through
           be-host-blocks' `instance_host::Runner` (the blocks its editors show, the headless
           editors open, `Headless`), tells its editors what this device hosts
           (`InstanceHost::hosting`), and keeps hosting what an editor of the block asks to.
           A local account's blocks have no live session, so nothing is hosted for them.
         - No test builds an `Embedded` that never says hello and checks it fails at
           `LOAD_TIMEOUT`: it spawns its app through the sandbox's guest calls, which
           be-sdk-root's native tests cannot make. Its headless use is covered with stub apps
           (`headless::tests`), and its load timeout by be-host's own and the host tests.
         - Built, 5g4e3: the root's side. be-sdk-root's `headless` follows the watch through
           the instance (`hear_through`, from `reach_through`, ending the hearing before),
           spawns each app with no screens (`Embedded::spawn_app`), has the stack open it
           there (`Embedded::open_headless`), lets go of those listed no more, and paces them
           (`headless::frame`), which be-root runs each frame without waiting on it and lists
           in its Running Apps panel. be-root's menu lists the blocks the instance keeps
           hosting beside the host's, each stopped where it is kept.
       - 5g4f. What remains of `HostCore`'s stack reads under `--root`, found while building
         the slices above. drive's `synced` and `offline` stay host-side until 5g6.
         - Built, 5g4f1: what the organization open needs each frame beside its stack, which
           be-host's frame did alone: the organizations listed again once the stack connects,
           contacts and share links polled (one opening another organization lists them again
           and opens it), and what editors watch of the account published (contacts, storage,
           mutes, what its settings keep offline, the reads kinds' layers). be-host-core's
           `StackState::serve_open`, which be-host's frame and `InstanceCore::run` both call;
           the instance forgets what it published for an organization as another opens, as
           be-host does.
         - Built, 5g4f2: the platform's lifecycle reaches the instance's stack. be-host tells its own
           stack the app went to the background (`be_host_stack::backgrounded`), came back,
           took the focus or found the network changed (`retry_now`), and seals what it owes
           in a hurried frame (`seal_owed`): under `--root` none of it reaches the instance.
           `be3:root` gains a watch of the host's lifecycle, which be-sdk-root relays to a
           `be3:stack` call, `lifecycle(change)`, of the instance it reaches, as it relays
           the host-applied settings. Built as `be3:root`'s `lifecycle()`, the changes since
           it last answered (`lifecycle`: background, foreground, hurried, the same change in
           a row told once), which be-sdk-root's `stack::relay_lifecycle`, started once at
           start, tells whichever stack the root reaches then (`Reach::lifecycle`: the host
           tells its own). Tested in be-wasm-root-host's
           `a_root_spawns_the_block_stack_with_its_grants_and_starts_it`, whose root takes
           each change and waits for the next once it told the instance.
         - Left for 5g6, which removes what they read: whether the desktop's programs own their
           windows' input (`desktop_host::configure`'s `owned`, read from the host's
           `StackState::showing`), and drive's `busy` (the host's stack's and its own reasons:
           an account or organization request pending, the dev workspace not open yet).
       - Built, 5g4g. The transfers of blocks between containers an editor asks for (delete,
         move, reorder, place, copy, restore), in be-host-blocks' `transfers`, which be-host
         and the instance run alike (`Transfers::queue`, stepped each frame). No editor takes
         part: a container's content changes through its type (`be_host_stack::change_child`,
         `replace_with_copy`), so a `TransferHost` gives only the types it knows its blocks by
         and where an Unlink's copy shows. Each is refused up front, with the notice the type's
         refusal gives, unless the account may edit what it changes (`be_host_stack::access`,
         under any simulated): a move's source and destination, a Restore's deleted root. The
         instance queues them from `act` (`RaisedTargets::transfer`).
         - A command is not scoped to the blocks its editor shows or places: apps are
           trusted today, so any editor may move or delete any block the account may edit
           (guides/apps/host_services.md). Scoping them comes with untrusted apps.
         - Not tested: a transfer an editor asks for under `--root`, run by the instance end
           to end; no host test moves a block in the files pane under `--root` yet.
         - Left for 5g6: drive's `busy` does not count the instance's transfers under way, as
           it counts be-host's (`Transfers::busy`); it reads the host's stack only.
       - 5g4h. The platform's watches and services for the instance's editors. be-host
         publishes what its platform parts know (displays, input devices and keyboard
         layouts, the desktop's windows and programs, Wi-Fi, media, the tray, notifications,
         the preference sources, be-host-base's watches) in its own process, and answers the
         service calls behind them there; an editor the instance serves hears its watches
         from the instance's process (`Forwarded::step`, `be_host_base::watches::published`),
         which publishes none of them, so under the switch the Settings and desktop editors
         would see none. `be3:root` gains a relay of the host's published watches and of the
         service calls an editor makes of the platform, which the root hands between the
         host and the instance it reaches, through `be3:stack` calls of their own, as it
         relays the host-applied settings; what each watch and service carries stays the app
         protocol's own encoding, which neither interface reads. Before 5g5.
         - Built, 5g4h1: the published interfaces. be-host-base's `watches` reads a relayed
           part beside its `WatchHost` (`relay_calls`, `relay_watching`, by source), which
           be-host fills each frame from the editors it serves for a root (`Forwarded`, whose
           calls nothing took before, under `Reach::Host` too) and from the instance's, through
           the root: `be3:root`'s `published` (the host's offer and values) to `be3:stack`'s
           `publish`, and `published-calls` and `published-watching` back to `call-published`
           and `published-watching` (be-sdk-root's `stack::relay_published`). A relayed call
           names the root's instance its editor runs in, from which the host works out its app
           (refusing an instance it runs none in), and whether its editor is the shell, which
           the trusted stack vouches for, taken only for an app declaring an editor a session
           opens in (`can_be_shell`); the host admits it as that app's own editor's
           (`published::admit_relayed`). A root that stops or is replaced takes what its
           instance relayed with it (`published::InstanceRelay`). The stack's own watches
           (be-host-base's `watches::STACK_OWNED`, published only through `publish_stack`,
           which `publish` refuses them to) are not relayed.
         - Built, 5g4h2: the platform services an editor asks of its host (`ServingHost`),
           which the instance's `InstanceHost` refused (guides/apps/host_services.md,
           "Platform services through the root"): a failure is among the instance's notices, a
           paste the root's to read, presence the instance's to keep; a link, a copy (rendered
           whole first) and a file picked or saved go to the root (`be3:stack`'s
           `service-requests` and `answer-service`), which opens the link and copies with its
           own host calls and asks the host for the dialog (`be3:root`'s `pick-file`,
           `save-file`), the app it is for worked out from the root's instance. At most one
           dialog of an editor waits. be-host's `RootShell` now opens the dialogs the editors it
           serves for a root ask for too, which it never did (`frame::open_file_dialogs`). Left
           out: a copy's lazy Files representation of the blocks it names, which be-host's own
           clipboard exports from its stack as pasted (`frame::app_clip`); the instance's copy
           carries what its editor rendered alone.
       - 5g4i. The platform's published interfaces reach apps as grants
         (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md), replacing 5g4h1's
         relay. Before 5g5.
         - Built, 5g4i1. be-host-base's `watches` publishes for any thread to read: what is published
           moves from a thread_local to a store kept by publishing thread, and a granted part,
           made on its instance's thread, reads its publishing scope's store (`Scope`, captured
           on the host's thread with `publishing_scope` as it grants, `GrantedPart::value`), and
           its scope's thread reads it (`with_granted`); a registry of granted
           parts (a `Weak` each: the watches it holds open and how often each was opened, and
           its calls, at most `watches::MAX_GRANTED_CALLS` of a method) sits beside `WatchHost` and the
           relayed part: `watched`, `openings` and `take_calls` read it, and a part whose
           instance stopped is forgotten as its `Weak` dies. Tests: a part's opens and openings
           count, its calls are taken, a dropped one is forgotten.
         - Built, 5g4i2. The grant. `be3:sandbox`'s `grant` gained `extension(extension-grant)`, a
           record of its `name` alone (room to narrow it later). The root asks for one per
           extension `editor-of` names (`EditorApp::extensions`, from the manifest) as it spawns
           an editor's app (`Embedded::spawn_app`); a headless editor is granted none.
           be-wasm-sandbox-host's `Server::grants` asks the host's `Capabilities::platform`, which
           be-host gives its root (`root::window::platform`): be-host-blocks'
           `platform_grant::grant` checks the manifest names the extension and the host offers
           something of it, else the spawn is refused. Its `PlatformInterface` answers the app's
           published calls and watch opens at its end of its channel and registers its part
           (5g4i1). Removed: the relayed part of `watches`, `be3:root`'s `published`,
           `call-published` and `published-watching`, `be3:stack`'s `publish`,
           `published-calls` and `published-watching`, be-sdk-root's `stack::relay_published`,
           `serve_offer`, `InstanceRelay`, `admit_relayed` and `gather_published`. What editors
           served outside a process's runtimes watch of the stack's own watches
           (`STACK_OWNED`) is read through a part of that process's own
           (`forwarded::ServedWatching`), in be-host and in the instance. The web refuses the
           grant (`NO_GRANTS_YET`). Left: an app's own Server still grants its workers nothing
           (`APPS_GRANT_NOTHING`), since nothing records what an app instance holds; the rule
           that a spawner grants only what it holds reaches its workers when one first needs a
           grant. A known regression, accepted while apps are trusted: the grant is per
           instance, so a revision preview's editor in a granted instance now makes published
           calls, which be-host's own runtimes refuse it (as the shell flag, 5g4i3); grants per
           editor would restore it (the decision's "Under study: the editor as a grant").
         - Built, 5g4i3. The shell. Each granted instance has one shell flag, false as it starts,
           kept by its handle (be-host-blocks' `platform_grant`, the handle the sandbox passes
           `Capabilities::platform`). `be3:root` gained `set-shell(instance)`: the root names
           the instance its session's editor runs in as it spawns it (be-root's `load_session`,
           whichever reach), and be-host applies it each frame (`Root::take_shell`,
           `platform_grant::set_shell`), setting the flag only on an instance of an app that
           `can_be_shell` and clearing every other's; an instance that loses it ends its
           shell-only watches (answered `Denied`) and drops its shell-only calls. The flag is
           keyed by the root that spawned the instance and its handle there (a root's handles
           start afresh: `grant(app, extension, root, instance)`, the root be-host's
           `roots_started`), and cleared as that root stops or is replaced
           (`platform_grant::clear_shell`). A known regression, accepted while apps are trusted:
           the flag is the instance's, where the relay admitted per editor, so every editor the
           shell's instance serves gets the shell's watches and calls: beside the session's own
           editor, the dialogs that editor runs in its app for what it places (a picker, a rename
           form, the Export dialog: `child-content`), and any other editor the host opens in that
           instance (`editor-of`'s app, which the root spawns once per session editor); the
           children it places run in pooled instances of their own. Grants per editor would
           restore it (the decision's "Under study: the editor as a grant").
       - Built, 5g4j. The platform's services a root serves the block stack's instance, an
         interface it hands its child
         (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): `be3:stack`'s
         `services` (pick-file, save-file, open-link, copy, each naming the root's instance the
         editor runs in), which the instance calls and the root answers on the instance's own
         channel (be-sdk-root's `Stack::serve`, with its own host's calls), each call answered
         when done and to that call alone. The instance asks for every dialog, link and copy its
         editors ask for, directly or behind another call of theirs (an export saved, an import
         picked), each step (`StackEditors::ask_platform`). Bounded: one pick or save of an
         editor waits (`ONE_AT_A_TIME`), at most `MAX_SERVICE_REQUESTS` calls wait on each side
         (what the instance asks past it waits in its queue, `Services::take`'s limit; the root
         refuses one past it), and a root that stops takes its instance and the calls with it.
         Deleted: `be3:stack`'s `service-requests` and `answer-service`, `ServiceRequest` and
         `ServiceAsk`, the instance's polling queue and be-sdk-root's `relay_services`.
         - Dropped: claiming an app's direct calls from the frames the root forwards, which the
           plan first had. The instance needs the platform behind its own calls too (an export,
           an import, a copy whose lazy representations only it can have rendered), so that
           claim would have left this path beside it. It comes back with the editor as a grant
           (the decision's section under study), where an editor's grants are its own.
         - Not tested end to end: an editor the instance serves under `--root` picking a file;
           the instance's bounds and answers are (`instance_services` tests), and so are the
           root's (be-sdk-root's `stack` tests: the call past the bound refused, every place
           given back, an answer for an instance let go of dropped). A call the instance cancels
           keeps its place until the host is done with it, as the dialog stays open there.
         - The `instance` a call names is the stack's instance's word, which neither the root nor
           the host checks against the editors the stack opened; the host takes only the app from
           it. Once a dialog names its app, the root must check it (be-host's
           `root::file_dialogs`).
     - Where the work stopped (paused after 5g4j, by the user's choice): everything through 5g4j is
       built. Next, in order:
       - 5g5, the web, below. The platform's grants refuse on the web (`NO_GRANTS_YET`) and the
         web offers no `be3:desktop` interface, so 5g4i asks nothing of it yet.
       - 5g6, the switch, below.
       - Granting and revoking while an instance runs
         (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Required"): the
         sandbox API grants and revokes an interface on a running instance; the root keeps each
         instance at the union of its open editors' grant sets (session editor, tab, preview,
         shell, headless), limited to what the person approved for the app; revoking ends the
         grant's watches and pending calls; with tests. A permission the person approves and
         withdraws while an app runs needs it. It also narrows what 5g4i2 and 5g4i3 record as
         known regressions: an app open only as a preview no longer holds the published calls,
         and the shell's grants go once no shell editor is open. While an app is open both ways,
         its preview shares the editor's grants, which is accepted (the instance is the boundary).
       - A design note on the editor as a grant
         (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Under study"), before
         anything more is built on it, including whether claiming an app's direct calls (5g4j)
         comes back with it.
       Left open from 5g4: the tests 5g4g and 5g4j list as missing end to end under `--root`, an
       app's workers granted nothing (5g4i2), and the root's check of the instance a service
       call names (5g4j).
     - 5g5. The web, before the switch: `?root=` spawns the instance in a worker, the accounts moved into its own
       directory in the origin's storage.
     - 5g6. The switch, natively and on the web, with `Reach::Host`'s removal, in one slice:
       be-host under `--root` takes the data directory's lock and hands the accounts over
       (`hand_over_accounts`) before the root starts, so before any instance can create
       `stack/accounts.sqlite3`; after `Kept` the database at the old name stays, stale,
       shown again only without `--root`. It runs a host of the platform's parts alone (its
       state and the host-applied settings in relayed mode, displays, the lock and power,
       input devices, the desktop's services, the login session, statistics, the clipboard
       and `open-page`): no `StackState`, `AccountStore`, block stack, `Forwarded`,
       `root/block_stack.rs`, `root/serving.rs` or `Hosts`, which go rather than stay behind
       a cfg; be-host's own UI keeps `HostCore`. be-root calls `reach_instance` at start, and
       again for an instance spawned in place of one that stopped; its `saving` watch moves
       there. `Reach`, `reach()`, `reach_through`'s `Host` and the host's twins go: the root
       holds the `Stack`, and `be3:root` loses `saving`, `ask-core`, `make-secret`, the editor
       calls, the block reads and `host-view.stack`, which be-wasm-root-host stops serving.
       drive's `synced`, `offline` and `busy` reach the stack through a `be3:root` export the
       root answers. The root tells the host whether the session's editor shows, which says
       whether the desktop's programs own their windows' input (`desktop_host::configure`'s
       `owned`, read from the host's `StackState::showing` until then). Switching organization and the discard it asks about move from
       `host-command` and `host-view`'s `discarding` to the stack's `core-command` and
       `core-view`, since the instance knows the changes unsaved. Close goes through the root,
       the one place that knows what is unsaved: the host asks the root before it closes (its
       window's close, a login session's log out), and the root reads the instance's `saving`
       and asks the person to discard, as be-host asks today (`close_requested`, which reads
       its own stack's `flush`); the root pushes the host no count. `core-failure.unsaved`
       counts the instance's changes alike. The host tests pass unchanged, and
       decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md is rewritten
       as the stack's instance serving them. What be-host does for an editor closing that
       `--root` never did (5g4d2), the switch keeps, each by its own route:
       - The session's editor closing itself (be-host closes the app, or logs out in a login
         session): the instance tells the root on a `be3:stack` watch, `closing(seen)`, and
         the root closes as its own Close does (`host-command`'s `close`, the login session's
         log out through `be3:root`).
       - The shell, or an editor's placer, closing another's editor (`may_close`; be-host
         drops its tab): the same watch names the editor (as `opened-in`), and the root lets
         go of the place showing it, as its embedded layer lets go of an editor no place
         shows.
     - be-host under `--root` opens no `AccountStore`. Before it spawns the instance, while it
       holds the data directory's lock, it hands its `accounts.sqlite3` to the stack's
       directory: it opens the database, checkpoints its WAL into it (`PRAGMA
       wal_checkpoint(TRUNCATE)`) and switches it to `journal_mode=DELETE`, so the file alone
       holds every account, and closes it; then it renames that one file into the stack's
       directory, on the same file system, and deletes any `-wal` or `-shm` left beside the old
       name. Start-up finishes a move a crash cut short the same way: a database at the old
       name and none in the stack's directory is moved again (checkpointing is idempotent),
       and stray `-wal` or `-shm` files at the old name are deleted.
     - A stack directory that already holds accounts keeps them, and a database at the old name
       is left where it is and not opened. That hides the accounts be-host added there after
       the move, by running without `--root`: they show again only without it. Without
       `--root`, be-host opens only its own copy, as before.
     - The stack's directory is the host's alone, never granted to another app: it holds the
       account's identity secrets.
     - The web after 5g has one writer of the accounts, the stack's instance in its worker,
       granted a directory of its own in the origin's storage. The host's worker moves
       `accounts.sqlite3` into that directory as native does, and under `?root=` opens the
       accounts no more.
     - The root shows the stack's notices (`be3:stack`'s `notices`) beside the host's, and
       routes `dismiss-notice` to whichever showed one. Both count their ids from
       be-host-base's counter in their own process, so the same id can name one of each: the
       root keeps the two sets apart (in its toasts and in what it dismisses), by numbering one
       set past the other or by keying each by where it came from.
     - The root relays the stack's `sign-in-pages` to `open-page` as sign-in pages. On the web a
       page opens only within a press (the browser blocks a tab opened outside one): be-host's
       `hear_stack` drops a sign-in page there today, the person pressing Open browser, while
       the instance queues them, so the root drops them on the web too.
   - 5h. Smaller updates. Within the instance, the reader reads the worker's `Seen` on its own
     thread, so the postcard handover and its diff (`seen::publish`, `Handover`) go for the
     guest and only native be-host keeps them until step 7. Across to the root, `core-view` is
     sent only when an area changed and split into a watch per area, as 4g6 split out `saving`,
     so a keystroke sends no account or session. Measured: the bytes crossing per keystroke in a
     large text block, which must not grow with the block.
   - 5i. Without a UI: an entry of the root that spawns only the stack and starts no surface,
     for Android's push (`device_push::receiving`, its RFC 8291 decryption moving into the stack)
     and background sync. Its memory is measured and recorded here. With it, an editor of the
     instance turns this device's pushes on or off (`be3:account`'s push switch,
     be-host-blocks' `serving/services.rs` calling `push_device::set`): no `push_device::Handler`
     is installed in the instance, so today it answers that this device cannot show
     notifications, while the device's push state (`PushDeviceWatch`, the host's) reaches the
     instance's editors relayed (5g4h1). The switch goes to the root and its host, which installs
     the handler (the web's and Android's), as the platform services do (5g4h2).

   Left for step 7: be-host-stack's native thread, tokio runtime, rustls, tungstenite and
   ureq path and its browser path (`web.rs`, `be-worker.js`, `be_worker_run`, `host_files.rs`'s
   keeper, which the stack's own files replace) go from be-host; be-host-runtime's `Forwarded`
   and its block serving go with be-host's own apps; `HostCore`'s core part goes. The CLIs (`be`,
   `be sync`) and be-server's tests keep be-block-client's native backend, so each build has one
   transport, but the crate keeps a native one for programs that are not guests.
6. Space as a guest, offscreen windows, and the host's OpenXR part, with late latching
   (plans/space_in_a_guest.md).
7. Strip the host: drop beui's widgets, text and fonts, the block stack, be-server and audio
   decoding. Update guides/apps/runtime.md, guides/desktop.md, guides/running/web.md,
   guides/running/drive.md, guides/beui/space.md, guides/pan_and_zoom.md and
   guides/testing_a_gui.md.
