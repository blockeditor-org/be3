# beui's platforms as a window library

Depends on: none.

beui's platforms become a cross-platform way to open windows and get every event, like SDL or
GLFW, knowing nothing of beui. beui's runner becomes one program built on them; be-host's
native shell under plans/host_as_platform_adapter.md is another, and is the reason this is
needed: "the host keeps the platform adapters… but no widgets, text or fonts".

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
- **The contract is typed in beui-core.** It uses:
  - `beui_core::clipboard`: `Clip`, `PasteAnswer`, `PasteRequest`;
  - `file_picker` and `file_saver`: their requests and answers;
  - `window`: `WindowState`, `WindowReports`, `Resize`, `Appearance`;
  - `program`: `Lifecycle`, `SafeArea`, `Setup`, `Waker`;
  - `touch_cursor` images.
- **Normalization is the runner's.** It does:
  - unit conversion at frame time (`Units::Physical/Logical/Points`);
  - `SCROLL_LINE` and `SCROLL_PAGE`;
  - host transforms;
  - a timestamp pushed as its own `Incoming::Time` after the event it stamps.
- **Pacing is beui's frame.** `Frame::wait` and `next(presenting)`, and the context's refresh
  interval.
- **One OS window on the desktop.** winit creates one window, and the runner defaults to
  `WindowHosting::None`, so every beui `Window` is an overlay in it. Only DRM (`Placed`), Space
  and the headless tests (`Any`) host several.
- **Layers.** Space, XR and drive are `beui_runner::Layer`s between the platform and the program,
  and XR's `Incoming::Controller` is a runner type.
- **Small leaks.**
  - `RunOptions` carries saved preferences, the accessibility dump and Vulkan device
    extensions.
  - The environment variables are `BEUI_PLATFORM` and `BEUI_LAYERS`.
  - Android's activity is `com.be3.beui.BeuiActivity`.
- **DRM and headless aren't platforms in this sense:** plans/beui_platform_drm_split.md, and
  step 5.

## The shape

- **`beui-platform-api`** (or `be-lib-ui-types` itself, if it stays small):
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
- **Each platform depends only on that crate and its OS bindings.** It owns windows, the event
  loop, pacing and the quirks of its OS, such as macOS momentum (decisions/beui_winit_drops_macos_scroll_momentum.md) and the touchpad and wheel modules.
- **`beui-runner` is beui's `App`.** It does the intake into beui's events (units, scroll lines,
  click counts), beui's frame, accessibility and the renderer.
- **One contract for every provider of windows.** The contract has the shape of the window
  interface the host serves the root guest, so that native platforms, the host serving guests,
  and Space serving the compositor (plans/space_in_a_guest.md) provide one interface.
- **Virtual platforms.** Space and XR implement the contract on top of another platform and a
  renderer, and drive is an event source. None is a layer inside beui's runner.

## Done means

- No platform crate depends on beui-core, beui-runner or beui-types. Every data type above lives
  in the API crate, and beui-core uses it from there.
- winit opens one OS window per beui `Window` that asks for one (hosting `Any` on the desktop):
  - popups and dialogs that escape their window;
  - dock tabs floated out.
- An example in the API crate opens two windows and prints every event with winit, and runs the
  same on the web and Android. It draws nothing with beui.
- `guides/beui/platforms.md` describes the contract, and `guides/beui/programs.md` beui's runner
  on it.

## Steps

1. **The API crate.** Move the data types out of beui-core into it. Platforms switch their
   imports; behaviour is unchanged.
2. **Turn it around.** Add the `App` trait and `PlatformHandle`, and make `beui-runner` an `App`.
   `Platform::run` takes an `App` instead of a `Launch`. Normalization moves into the runner's
   intake; events carry their own timestamps. be-host's `--root` path takes events as an `App`
   rather than through beui's `Program::input` hook (step 4f1 of the host plan).
3. **Multiple windows in winit.** One surface per window, reports per window, focus and raising,
   and popups placed relative to their owner where the OS allows.
4. **Windows pacing.** Revert the `WM_PAINT` hold (`presents.rs`, `REDRAW_WAIT`) and measure input
   latency with a 1000 Hz mouse again; keep only what the measurement supports.
5. **Headless.** Split it into a dummy platform (scripted events, a virtual clock, offscreen
   windows) and beui's test harness on top (document, paintings, drive).
6. **Layers.** XR's controllers join the input vocabulary. The space layer stays as it is until
   plans/space_in_a_guest.md moves it.
7. **Guides.** `guides/beui/platforms.md`, `guides/beui/programs.md`, `guides/apps/runtime.md`.

Gamepads are not in the vocabulary; add them when a program needs them.
