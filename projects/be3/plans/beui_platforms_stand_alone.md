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
- **Services.** `PlatformServices` covers copy, paste, share, picking and saving files,
  fullscreen, raising and showing a window, each method with a default.
- **Accessibility.** The platforms host AccessKit's adapters and its whole lifecycle (first tree,
  actions, deactivated), which SDL and GLFW don't have.
- **Dependencies.** winit, Android and the web platform depend only on `beui-core`, `beui-types`
  and `beui-runner`. `beui-web-input` (DOM events to `Input`, the IME mirror, the text agent)
  depends only on `beui-types`.

**Tied to beui:**

- **The platform runs beui.** `Platform::run(Launch)` receives beui's `Context`, `Program` and
  layers, builds `beui_runner::Runner` itself, and drives its frame, present, reports, close,
  lifecycle and accessibility calls (`beui-platform-winit/src/lib.rs`).
- **The contract's types are in `be-lib-window-system`, but platforms still take them through
  beui.** The clipboard (`clip`, `clipboard`), the file picker and saver, `WindowState`,
  `WindowReports`, `Resize`, `WindowSize`, `Appearance`, `SystemBars`, `Lifecycle`,
  `SafeArea`, `Setup`, `Waker` and the touch cursor live there; the platforms still depend on
  beui-core, beui-types and beui-runner for `Launch` and the runner.
- **Normalization is the runner's.** It does:
  - unit conversion at frame time (`Units::Physical/Logical/Points`);
  - `SCROLL_LINE` and `SCROLL_PAGE`;
  - host transforms;
  - a timestamp pushed as its own `Incoming::Time` after the event it stamps.
- **Pacing is beui's frame.** `Frame::wait` and `next(presenting)`, and the context's refresh
  interval.
- **One OS window on the desktop.** winit creates one window, and the runner defaults to
  `WindowHosting::None`, so every beui `Window` is an overlay in it. Only DRM (`Placed`), Space
  and the headless tests (`Any`) host several. Several OS windows are set aside
  (projects/be3/plans/deferred/desktop_multiple_windows.md); the contract still names a window on every event
  and request, so they need no change to it.
- **Layers.** Space, XR and drive are `beui_runner::Layer`s between the platform and the program,
  and XR's `Incoming::Controller` is a runner type.
- **Small leaks.**
  - `RunOptions` carries saved preferences, the accessibility dump and Vulkan device
    extensions.
  - Android's activity is `com.be3.beui.BeuiActivity`.
- **DRM and headless aren't platforms in this sense:** projects/be3/plans/beui_platform_drm_split.md, and
  step 7.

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
  and drive is an event source; neither is a layer inside beui's runner. Space becomes one
  under projects/be3/plans/space_in_a_guest.md, which moves it; until then it stays a runner layer.

## Done means

- No platform crate (winit, web, Android, and the dummy platform split from headless) depends on
  beui-core, beui-runner or beui-types. Every data type above lives in `be-lib-window-system`,
  and beui-core uses it from there.
- XR and drive are not runner layers. Space is the one layer left in beui's runner, for
  projects/be3/plans/space_in_a_guest.md to move.
- A conformance suite checks that every platform answers the contract alike (step 11).
- An example in the API crate opens a window and prints every event with winit, and builds for
  the web and Android. It draws nothing with beui.
- `projects/be3/guides/beui/platforms.md` describes the contract, `projects/be3/guides/beui/programs.md` beui's runner on
  it, and `projects/be3/guides/apps/runtime.md` what changed for the host.

Code for Windows, macOS and Android is compile-checked and reviewed, never run on its platform;
behaviour is tested on Linux (winit under X11 or Wayland, the web build, headless).

## Steps

2. **The `App` trait and `PlatformHandle`, beside `Launch`.** Define both in the API crate, and
   make `beui-runner` implement `App`, with `Launch` building that `App` so every platform keeps
   working unchanged.
3. **winit runs an `App`.** `beui-platform-winit`'s `Platform::run` takes an `App` instead of a
   `Launch` and drops its dependencies on `beui-runner`, `beui-core` and `beui-types`; its pacing and the
   touchpad and wheel modules stay in it. Windows code (including `presents.rs`'s `WM_PAINT`
   hold) moves as is. Depends on: step 2.
4. **Web and Android run an `App`.** The same for `beui-platform-web` (with `beui-web-input`)
   and `beui-platform-android`, compile-checked for Android. Depends on: step 2.
5. **Events carry their own timestamps.** Each event the platform hands carries its time,
   physical coordinates and scale, and the wheel tagged as lines or pixels; `Incoming::Time` goes,
   and unit conversion and `SCROLL_LINE`/`SCROLL_PAGE` happen in the runner's intake. Depends on:
   steps 3 and 4.
6. **be-host's root takes events as an `App`.** be-host's `--root` path receives the platform's
   events as an `App` rather than through beui's `Program::input` hook. `Launch` is deleted.
   Depends on: step 5.
7. **Headless.** Split it into a dummy platform (scripted events, a virtual clock, offscreen
   windows) that runs an `App`, and beui's test harness on top (document, paintings, drive).
   Depends on: step 2.
8. **XR and drive off the runner's layers.** XR's controllers (`beui_runner::Controller`) join
   the input vocabulary, XR becomes a virtual platform over another, and drive an event source.
   The space layer stays as it is. Behaviour is tested with the Space simulator and drive on
   Linux; XR on a headset is not tested. Depends on: step 6.
9. **Small leaks.** `RunOptions` stops carrying saved preferences, the accessibility dump and
   Vulkan device extensions (they go to what needs them), and Android's activity
   (`com.be3.beui.BeuiActivity`) is named for the window system, not beui. `BEUI_PLATFORM` and
   `BEUI_LAYERS` stay: they choose how beui's runner starts.
   Depends on: step 6.
10. **Guides.** `projects/be3/guides/beui/platforms.md`, `projects/be3/guides/beui/programs.md`, `projects/be3/guides/apps/runtime.md`.
    Depends on: steps 6 to 9.
11. **A conformance suite for the contract.** Scripted OS-level input (key presses with
    layouts and the input method, pointer and touch, wheels in lines and pixels, touchpad
    gestures, scale changes, window resizes and closes, clipboard round trips) goes in at each
    platform's OS side, and the events and window reports that come out of the contract are
    checked against one expected list, the same for every platform. Run on Linux against winit
    under X11 and under Wayland (in a nested compositor), the web build in headless Chromium,
    and the dummy platform; Windows, macOS and Android code is compile-checked only. A
    difference between platforms is fixed in the platform, never by a test expecting it.
    projects/be3/guides/beui/platforms.md says how to run it and add a case. Depends on: steps 5 and 7.

Gamepads are not in the vocabulary; add them when a program needs them.
