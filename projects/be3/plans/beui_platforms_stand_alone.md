# beui's platforms as a window library

Depends on: none at the plan level; see each step.

beui's platforms become a cross-platform way to open windows and get every event, like SDL or
GLFW, knowing nothing of beui. beui's runner becomes one program built on them; be-host's
native shell under projects/be3/plans/host_as_platform_adapter.md is another. The reason is the contract,
not be-host's dependencies: the window interface the host serves the root guest
(projects/be3/plans/host_as_platform_adapter.md step 23) and Space serves the compositor
(projects/be3/plans/space_in_a_guest.md) is this contract, so every platform answers one interface the same
way, and a feature or a fix is made once rather than per platform. Whether be-host still links
beui afterwards is projects/be3/plans/host_as_platform_adapter.md step 31a's question.

## Where it stands

**Already neutral:**

- **The event vocabulary.** `be-lib-ui-types` and `be-lib-ui-keys` (serde only, generated from WIT,
  shared with the app protocol) hold:
  - `Input`, `Key`, `KeyPress`, `Modifiers`;
  - pointer buttons, touch phases, pens, touchpad gestures, the back gesture, scroll deltas;
  - IME events.
- **The window vocabulary.** `WindowRequests`, `WindowRequest` (open, resize, raise,
  `BeginMove`, `BeginResize`, place, close) and `WindowReport` are in `be-lib-ui-types`, and
  preferences in `be-lib-ui-preferences`.
- **Renderers.** A platform names no renderer: it hands a raw window handle to the loader it is
  given (`beui-runner/src/renderer.rs`, `WindowHandle`).
- **Services.** `PlatformHandle` covers copy, paste, share, picking and saving files,
  fullscreen, raising and showing a window, each method with a default.
- **Accessibility.** The platforms host AccessKit's adapters and its whole lifecycle (first tree,
  actions, deactivated), which SDL and GLFW don't have.
- **Dependencies.** winit, Android and the web platform depend only on `beui-core`, `beui-types`
  and `beui-runner`. `beui-web-input` (DOM events to `Input`, the IME mirror, the text agent)
  depends only on `beui-types`.

**Tied to beui:**

- **The platform runs beui.** winit, the web (with beui-web-input) and Android run an `App`
  (`be_lib_window_system::platform::Platform`) and depend on the API crate, be-lib-ui-types and
  be-lib-geometry alone; beui-host-window and beui-host run them through
  `beui_runner::ThroughApp`, as they do the dummy platform (be-lib-window-dummy) that headless
  runs on. DRM still implements beui-runner's own
  `Platform::run(Launch)`, which receives beui's `Context`, `Program` and layers, builds
  `beui_runner::Runner` itself, and drives its frame, present, reports, close, lifecycle and
  accessibility calls; removing `ThroughApp` and that trait is the first thing to land once they
  run an `App` too.
- **The contract's types are in `be-lib-window-system`, but platforms still take them through
  beui.** The clipboard (`clip`, `clipboard`), the file picker and saver, `WindowState`,
  `WindowReports`, `Resize`, `WindowSize`, `Appearance`, `SystemBars`, `Lifecycle`,
  `SafeArea`, `Setup`, `Waker` and the touch cursor live there; the platforms still depend on
  beui-core, beui-types and beui-runner for `Launch` and the runner.
- **Normalization is the runner's.** A platform running an `App` hands each input with its
  time and scale, in physical pixels; the runner converts it to logical pixels by that scale and
  to points at frame time, and applies `SCROLL_LINE` and `SCROLL_PAGE` and host transforms.
  DRM, beui's test harness and beui's layers still push the runner's `Incoming` in `Units`.
- **Pacing is beui's frame.** `Frame::wait` and `next(presenting)`, and the context's refresh
  interval.
- **Every window an `App` has is in the contract; only the main one draws.** `App::windows`
  lists each with its placement, size, `WindowState` and `WindowReports`, main first and like
  any other; a platform gives each its surface and size by its `WindowId`. A platform that
  hands the app `Displays` through `Setup` has the runner host windows `Placed`: each beui
  `Window` placed on a display joins the list, and the dummy platform opens it offscreen at
  that display's size and scale (`BEUI_HEADLESS_DISPLAYS`). The runner draws only the main
  window's layers, to the main surface.
- **One OS window on the desktop.** winit creates one window, and the runner defaults to
  `WindowHosting::None`, so every beui `Window` is an overlay in it. Only DRM (`Placed`), Space,
  a platform with displays (`Placed`) and the headless tests (`Any`) host several. Several OS windows are set aside
  (projects/be3/plans/deferred/desktop_multiple_windows.md); the contract still names a window on every event
  and request, so they need no change to it.
- **Layers.** Space, XR and drive are `beui_runner::Layer`s between the platform and the program.
  XR's controllers are the contract's (`be_lib_window_system::controller`, `Event::Controller`).
- **DRM isn't a platform in this sense yet:** projects/be3/plans/beui_platform_drm_split.md.

## The shape

- **`be-lib-window-system`**, the API crate (made; it holds the data types so far). Its name says what it is (a window system's
  contract, as SDL or GLFW offer one) without naming beui, and is not confusable with
  `be-sdk-beui-platform-api` (the app SDK's beui platform) or with `be-lib-ui-types` (the
  serde vocabulary it re-exports or absorbs). It holds:
  - the event, request and report vocabulary;
  - an `App` trait the platform calls:
    - every event, with its window, its own timestamp, physical coordinates and the scale, and
      the wheel tagged as lines or pixels;
    - a frame with its deadline;
    - "presented";
    - lifecycle;
    - accessibility requests and actions.
  - a `PlatformHandle` the app calls back on:
    - open, resize, place and close windows, with the requests above;
    - the clipboard, files, share, the IME area, cursors and pointer lock;
    - AccessKit tree updates;
    - a waker for other threads;
    - each window's raw handle and size for a renderer.
- **The contract has values of its own where beui's are rich.** A window's clear colour is an
  `Rgba` and a cursor picture is `CursorPixels` (`be_lib_window_system::window`), not beui's
  `Color32` and `Image`. They convert only in beui-types' `From` impls, as beui fills the window
  state and as beui's renderers read it back; no platform converts.
- **Each platform depends only on that crate and its OS bindings.** It owns windows, the event
  loop, pacing and the quirks of its OS, such as macOS momentum (projects/be3/decisions/beui_winit_drops_macos_scroll_momentum.md) and the touchpad and wheel modules.
- **`beui-runner` is beui's `App`.** It does the intake into beui's events (units, scroll lines,
  click counts), beui's frame, accessibility and the renderer.
- **One contract for every provider of windows.** The contract has the shape of the window
  interface the host serves the root guest, so that native platforms, the host serving guests,
  and Space serving the compositor (projects/be3/plans/space_in_a_guest.md) provide one interface.
- **Virtual platforms.** XR implements the contract on top of another platform and a renderer,
  once Space, which it composites, leaves the runner under projects/be3/plans/space_in_a_guest.md; until
  then both stay runner layers. drive stays a runner layer: what it reads is beui's own
  (projects/be3/decisions/drive_stays_a_layer_in_beuis_runner.md).

## Done means

- No platform crate (winit, web, Android, and the dummy platform split from headless) depends on
  beui-core, beui-runner or beui-types. Every data type above lives in `be-lib-window-system`,
  and beui-core uses it from there.
- XR is not a runner layer. Space is the one platform-facing layer left in beui's runner, for
  projects/be3/plans/space_in_a_guest.md to move; drive stays one by design.
- A conformance suite checks that every platform answers the contract alike (made:
  projects/be3/guides/beui/platforms.md, Conformance; winit under X11 runs only where Xvfb is
  installed, as the guide says why).
- An example in the API crate opens a window and prints every event with winit, and builds for
  the web and Android. It draws nothing with beui.
- `projects/be3/guides/beui/platforms.md` describes the contract, `projects/be3/guides/beui/programs.md` beui's runner on
  it, and `projects/be3/guides/apps/runtime.md` what changed for the host.

Code for Windows, macOS and Android is compile-checked and reviewed, never run on its platform;
behaviour is tested on Linux (winit under X11 or Wayland, the web build, headless).

## Steps

5. **Each listed window draws to its own surface.** The runner draws each window `App::windows`
   lists to `PlatformHandle::surface` of its id, at its own scale and with its own damage, not
   only the main one, and loads a renderer surface per window. Done when: a test on the dummy
   platform with two displays paints a window placed on the second into its own offscreen
   surface.
6. **Launch goes.** be-host's root runs as an `App` on the platform, the root's input already in
   the contract's terms (`Program::input`, `be3:root`'s `input.deliver`); `Launch`,
   `beui_runner::ThroughApp` and beui-runner's own `Platform` are deleted, every platform
   running an `App`. Depends on: projects/be3/plans/beui_platform_drm_split.md step 4.
8. **XR off the runner's layers.** XR (`XrSpace`, the Space layer and a headset) becomes a
   virtual platform over another as Space leaves the runner, its controllers feeding Space's guest
   (`Event::Controller`, already in the contract). Behaviour is tested with the Space simulator on
   Linux; XR on a headset is not tested.
   Depends on: projects/be3/plans/space_in_a_guest.md step 3.
10. **Guides.** `projects/be3/guides/beui/platforms.md`, `projects/be3/guides/beui/programs.md`, `projects/be3/guides/apps/runtime.md`.
    Depends on: steps 6 and 8.

Gamepads are not in the vocabulary; add them when a program needs them.
