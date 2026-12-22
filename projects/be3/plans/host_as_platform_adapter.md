# The host as a platform adapter

Depends on: none at the plan level; see each step.

be-host shrinks to what is the platform: windows and input, the GPU, the wasm engine and OS
services. Everything with a UI moves into wasm guests: a root guest the host calls synchronously,
which is the app, and below it the shell and apps as today. The root guest runs the block stack
as an instance of its own, and the host knows nothing of it.

The goal: be-host knows nothing of blocks or of be3. It opens a window and runs the root wasm.
Its job is to run a wasm file and give it the system functions it needs: opening windows,
spawning other wasms with the access each is granted, files, the network, timers, the GPU and
the OS's services. Everything about blocks, accounts, workspaces, apps' manifests and settings
is the root's and the guests' it spawns.

Why:

- An app written once behaves the same everywhere only if the host does. With the compositor and
  shell in wasm, the host's own UI is identical on every platform.
- beui is compiled twice today: natively into be-host, and to wasm in the beui app library
  (projects/be3/guides/app_libraries.md), which already runs on every platform. Afterwards only the wasm copy
  is left.
- A small native host is less code to port and check per platform.
- A feature is built once against the host's contract rather than once per platform: be-host is
  the operating system and be-root the app, compiled once and the same everywhere, so the app
  holds no platform-gated code and no feature has a second implementation for one platform.

This plan adds no security boundary. Every guest is trusted, as every app is today
(projects/be3/decisions/plugins_are_trusted_for_now.md), and the host keeps only the per-app rules it already
enforces (projects/be3/guides/apps/host_services.md), such as a revision history editor being unable to change
a block.

## The shape

```
host (native, per platform)
 └─ root guest (be-root): the compositor, or Space while it is on, driving it    synchronous
     ├─ the block stack: its own instance and thread, spawned by the root guest
     │   └─ type modules: an instance each, spawned by the block stack
     └─ the shell (workspace-ui, or the desktop app under --desktop) and apps     asynchronous
```

The compositor is a fixed root. workspace-ui stays the shell, as an editor the compositor runs,
rather than becoming the root itself. A root is a staged app flagged `"root": true`
(projects/be3/decisions/a_root_is_a_staged_app_flagged_root.md), linked against beui as an app is
(projects/be3/decisions/a_root_links_beui_as_an_app_does.md); be-root (`projects/be3/crates/be-root`) is the real one, on
be-sdk-root and be-sdk-beui-root. projects/be3/guides/apps/runtime.md says how the host runs it.

Where it stands:

- be-host always runs a root: be-root, unless `--root=APP` (natively) or `?root=APP` (on the
  web) names another. Android runs be-root too.
- The root reaches the block stack through the stack's instance
  (`projects/be3/crates/be-host-stack-instance`, `be3:stack`; `Reach::Instance`), which be-host grants the
  network, timers, files and type modules (natively `src/root/window.rs`, on the page
  `src/root/page.rs`), and be-host keeps the platform alone (`src/host_platform.rs`).
- be-host still knows about blocks in places: `be3:root`'s calls and types, the settings it
  applies, app discovery, grants, and the crates it links. Step 32 lists them.

## What the host keeps, and what moved into the root

The root (be-root, over be-sdk-root, be-sdk-beui-root and be-sdk-app-host) holds the compositor:
app views and the children they place, anchored views, the desktop's floating windows
(be-sdk-window-stack), the camera of pan-and-zoom editors
(projects/be3/decisions/a_roots_camera_is_the_host_camera_for_its_editors.md), the palette, the focus and F6
between surfaces, routing input (Input, below), pacing and settling its apps, grafting their
accessibility trees, and every piece of the host's UI: the lock screen, onboarding and accounts,
dialogs, toasts, the menu and the host panels. These moved, and be-host's own copies of them
(`src/ui`, `src/compositor`) are gone.

What be-host keeps:

- The platform adapters: winit, DRM, Android and the web page, with window state, input
  normalization, the clipboard, IME and file drags. Today they are beui's runner
  (`beui_host_window::run_program`, with `RootShell` as the program, handing the platform's raw
  input to the root through beui's `Program::input`); projects/be3/plans/beui_platforms_stand_alone.md leaves
  them carrying no beui.
- Compositing the layer list the root answers each frame (The layer list, below): natively a
  wgpu pass that draws each layer's texture as a quad (`beui::native::compose`, in
  `src/root/window.rs`, redrawing only the area that changed), on the web a canvas per layer in
  `#layers`, placed and stacked by CSS (`src/root/page.rs`, `src/root/canvases.rs`'s `canvas_style`).
  Program windows are layers of the host's own (`Surface::Host`).
- No routing of its own. The root routes every input with be-lib-input-router; be-host delivers
  only what the root hands back for the host's own surfaces (`frame-done.host-input` to
  `DesktopHost::deliver`). be-host calls nothing of the router; it reaches it only as
  be-lib-layers' dependency.
- A wgpu device every guest draws on, the GPU proxy (`be-wasm-gpu-host`), the wasm engine, the
  linker (`be-wasm-link`) and the sandbox service (`be3:sandbox`).
- Capabilities guests are granted (The sandbox API): files in the data directory and the lock
  that keeps a second be-host off it, WebSocket and HTTP, timers on the frame clock, randomness,
  opening URLs, push and notifications, sound output as PCM, password checks (PAM),
  read-only statistics, and the platform's published interfaces.
- Through `be3:root` to the root alone: the screen lock and its power actions, applying display
  and input settings the root hands it as plain values (step 32), the clipboard, notices, file
  dialogs, the fonts, the lifecycle.
- The AccessKit platform adapters, fed the one tree the root publishes (`frame-done.accessibility`),
  with actions handed back to it (`input.act`).
- drive's socket and the clock controls (`clock`, `hurry`, `pause`, the pinned wall clock) and the
  platform's commands (`shot`, the dialogs drive stands in for); `tree`, `find`, `paint`,
  `settle` and the rest reach the root.
- OS desktop integration: be-host-wayland, be-host-services and be-host-win32*, and the login
  session.
- Later, OpenXR (step 30).

The host has no text and no fallback UI of its own. A window opens at once and shows a plain
background colour until the root commits its first frame. Where be-host already owns what the
screen shows before then, it keeps that instead: on Android the splash screen, held by
`MainActivity` until the root's first frame shows something (`rootShown`); in the login session
what the display showed; on the web DOM text while the root loads. A root that fails before its
first frame closes the window, and be-host exits saying why.

## The root guest

The root guest is the app. If it traps, be-host exits as it would on a panic. Apps below the root
are restarted by the root.

The host calls it inline on its frame thread (`be3:root`, `projects/be3/crates/be-wasm-root-api`;
`projects/be3/crates/be-wasm-root-host`'s `Root`). Its frame export is resumable: inside, the root writes async
Rust that awaits its children's commits and races them against `host.deadline`; a step that
leaves the frame unanswered is `Pending`, and the host steps it again as its instances answer or
the deadline passes, so a child the root resized or moved is drawn in its new place in the same
frame, as projects/be3/guides/apps/runtime.md (Settling) says. The engine needs no async support, so this works
on V8 natively and on the page's main thread alike. Natively a host frame may step the root more
than once (`RootShell::frame`, `ROOT_PASSES`) so what the host serves after the root's frame
reaches an app in the same frame; the page does too, from the host frame that shows the root's
answer.

Its rules: it is be-host's own module, staged with it, never one from user bytes; it never
blocks its main thread (no waiting on atomics or on locks another thread may hold); its own calls
have no deadline, only waiting for children does; while Space is on, Space is the root and drives
the compositor in the same host frame (step 30); on the web it runs on the page's main thread,
called from `requestAnimationFrame` or the XR session's frame callback, since WebXR runs only there
and a page cannot call into a worker synchronously.

## The layer list

Each frame the root returns, for each OS window, its layers in z-order (`be-lib-layers`'
`LayerList`): a surface handle, a 2D affine transform, a clip (a rectangle or rounded rectangle),
an opacity, whether it is shown, and its input areas. The surfaces are the root's own
(`Surface::Root`), each instance's screens and anchored views (`Screen`, `Anchored`, named by the
root's `instance` handle), surfaces the host owns such as program windows (`Host`).

- **Only the host composites app surfaces.** No guest reads another instance's pixels: on the web
  it could not, since each app worker has its own GPU device. A guest gets back only windows the
  host composited for it (Space). Nothing in the host blurs; an app that wants a blurred backdrop
  draws one from its own content.
- **Damage:** layers keep stable ids, and the host redraws where a layer moved, appeared or went,
  or where its surface presented changes, for e-paper's `FB_DAMAGE_CLIPS`.
- **OS windows:** the root opens, sizes and closes them (one per display, dock tabs floated out,
  popups that escape their window) with `WindowRequests`, and the host answers with
  `WindowReports`. Today the root has the host's one window (step 23).
- **Offscreen windows:** the root may also open a window the host composites into a texture or a
  headset swapchain image instead of onto a screen. Only Space uses them (step 23).
- OS compositor planes may later take over the native pass.

## Input

The root routes every event to the surface it is for, from the areas each layer declares, with
be-lib-input-router (be-sdk-root's `Windows`: a `Router` per window over the layers it drew last),
as beui routes inside a document (projects/be3/decisions/beui_hit_areas_are_declared.md; projects/be3/guides/beui_keyboard.md,
One input path). beui-core's forwarding catchers use the same router, so its rules live in one
place. The host hands the root the platform's raw input for each window in the window contract's terms
(its physical pixels at their scale to the root's point), timed on the frame clock
(`input.deliver`), file drags (`input.drag-files`) and accessibility actions (`input.act`), and
sets what the root asks of the window (`frame-done`'s cursor, pointer lock, every sample, input
method area, fullscreen).

Each layer declares its hit area, its gesture area (where its placer's camera takes wheel, pinch
and pan-drag first), the presses it claims while modifiers are held (its app's
`frame-report.claims`), whether it captures presses (a scrim, a popup), whether a press focuses
it, and its placer. The router's rules are be-lib-input-router's (its crate docs): one hit test
against the last committed list, gesture claims and press claims outermost first
(projects/be3/guides/pan_and_zoom.md, Gestures), each surface told the modifiers held before a press or a
wheel reaches it, a press holding the pointer until every button lifts, keys to the focus but the chords
the root intercepts (be-host keeps no list of them), a key's release where its press went, the
pointer lock only for the focused surface, a press handed to its placer (`pan_drag()`), and drag
and drop between surfaces as a session the router owns.

After a resize, input is routed against the list drawn at the old size until the next frame
draws, though a press already held still reaches its holder.

## The sandbox API

`be3:sandbox` (`projects/be3/crates/be-wasm-sandbox-api`; projects/be3/guides/apps/runtime.md, Backends) compiles modules
and spawns instances of staged apps or of modules from bytes, each with a channel that speaks the
app protocol; on the web each instance is a Web Worker and nothing compiles synchronously on the
page's thread. Guests run on V8 natively and in the browser (projects/be3/decisions/guests_run_on_v8.md), so a
guest that must be deterministic stays on wasmi (the Games app's tabletop-host).

Grants are interfaces a spawner hands its child
(projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): the capabilities (`net`,
`timers`, `files`), the sandbox for type modules or workers, and the platform's extensions. Only the root's
sandbox grants; what any other instance spawns is granted nothing (`GRANTS_NOTHING`) until one first needs a
grant, when the rule that a spawner grants only what it holds reaches them. That is where it
stands, not where it ends: staged modules go (step 39), and the root's sandbox becomes the one
every app gets (step 40). On the web instances
are granted everything but the platform's extensions, which the web host offers none of yet, so
an app that names one runs without it, as natively where the host offers nothing of it; the sandbox is served in the
granted instance's worker as natively on its thread
(projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).

## The block stack

The block stack is an instance the root spawns (projects/be3/decisions/the_block_stack_instance_serves_its_editors.md):
`projects/be3/crates/be-host-stack-instance`, a staged guest of be-host's own flagged `"stack": true`, granted
files (`files("stack")`), timers, the network and the sandbox for its type modules. It runs the
worker and the reader on one executor, its core (be-host-core: accounts, keys, organizations,
sessions and profiles, invitations, contacts, agents) and the serving of every editor
(be-host-blocks' `StackEditors`), and exports `be3:stack`. The root relays an editor's frames to
it structurally; the stack keeps every per-app rule. `Seen` never crosses: what crosses is
`core-view`, `saving`, the notices, the settings, the platform services its editors ask for, and
the editors' frames. Neither the root nor the stack ever spins or waits
(projects/be3/decisions/guests_are_single_threaded.md).

- **Its data:** the instance owns its own directory and its `accounts.sqlite3` from the switch.
  Nothing is carried over from be-host's data directory: whoever has old data deletes it, as for
  any format change (projects/be3/guides/frozen_formats.md). The stack's directory is the host's alone, never
  granted to another app: it holds the account's identity secrets.
- **Network:** WebSocket and HTTP through `be3:capabilities`. Natively the proxy credential header
  is allowed; the web refuses it, as a browser does.
- **Native builds:** the crates stay portable, so their native tests, be-server and the CLIs keep
  building natively, with be-block-client's native transport.

Costs: `./scripts/verify` compiles the stack and SQLite to wasm beside the native builds the tests
need; wasm runs roughly 30% slower, which native guests could later win back.

## Other moves

- **The clock:** the host owns the frame clock and hands it to every guest. drive's stopped
  clock, its pinned wall clock and `STOPPED_CLOCK_FRAME_BUDGET` apply to all guests alike,
  granted instances' timers included (`Server::hold_clock`). drive's hurry is no clock rate: it
  reaches the stack's instance as `Lifecycle::Hurried` and `Unhurried`. With a headset, the clock is `xrWaitFrame`'s
  predicted display time.
- **Sound** is PCM output from the host, decoded in guests; hardware video
  decoding into textures, if it comes, stays in the host.
- **Memory:** the root decides which idle apps to stop; the host enforces hard limits
  (`APP_MEMORY` per instance) and reports memory pressure (`host.memory-pressure`).
- **The HTML core:** on the web the root and shell still draw to canvases. Moving them onto
  beui's HTML core (projects/be3/VISION.md) is left to a later plan.

## Steps

Each step lands on its own.

10. **Without a UI.** be-root runs without a UI where its host says so (`host.background`), and
    Android's push receiver asks the stack's instance through it (`android_push::ask`): through
    the activity's root while it runs, else a root run without a UI for the ask
    (`root::run_background`). Left:
    - Background sync has no caller until a platform schedules one.


23. **The root opens OS windows and offscreen windows.** The root opens windows beside the host's
    own (made: projects/be3/guides/apps/runtime.md; `frame-done.window-requests` and
    `frame-request.windows` and `reports`, in be-lib-ui-types' `WindowRequest` and `WindowReport`).
    Offscreen windows are made too (`WindowPlacement::Offscreen`, shown through
    `Surface::Offscreen`). What is left, each landing on its own: with them the root opens a window
    per display, floats dock tabs out and lets popups escape their window; input to an offscreen
    window as the layer showing it is hit. With them, a lock layer per window or
    display, each its size; a floating window kept within the work area of the display it is on,
    not the view it opened from; an `at-pointer` window opened at the pointer as the window it was
    last seen in saw it, in desktop points (`Opener::pointer` is noted only for the main window in
    `Root::input`); intercepted chords per window; and files dragged from outside
    named by the window they are over (beui's `Incoming::FileDrag`, `Program::file_drag` and
    be-host's `Taken::Files` name none, so the host hands the root every drag as its main
    window's). What a frame asks of each window is the root's per window (`frame-done.windows`);
    while its windows show as overlays in the host's one window, be-host shows the cursor and
    pointer lock of the window the pointer is over and the input method and pastes of the one
    last pressed in. The window contract has a `WindowState` per window (`App::windows`); a
    cursor and an input method per OS window come with several OS windows
    (projects/be3/plans/deferred/desktop_multiple_windows.md). Done when: a root test
    shows each of these. The root's window interface is the window contract's
    (projects/be3/plans/beui_platforms_stand_alone.md, made as far as this needs: the window vocabulary in the
    API crate, the platforms turned around and the root's input in the contract's terms). Touches be-wasm-root-api, be-wasm-root-host, be-sdk-root,
    be-root, be-host's `src/root*`.
    Depends on (the window per display): projects/be3/plans/beui_platforms_stand_alone.md step 5.

30. **Space as a guest, and the host's OpenXR part, with late latching.**
    Depends on projects/be3/plans/be3_gpu_is_wasi_webgpu.md, projects/be3/plans/beui_platforms_stand_alone.md and step 23.
    Space (`beui-layer-space`) moves into a guest of its own: while it is on, it is the root and
    drives the compositor, which, like every app, knows nothing of VR. The host's part is OpenXR
    (beui-layer-xr without its beui `Layer` wrapper) and compositing a composition layer's panel
    straight into its swapchain image (other panels are step 23's offscreen windows), with the latest poses latched into the root's GPU work. The detail is
    projects/be3/plans/space_in_a_guest.md.

31. **Strip the host.** In three parts.

   31a. **What beui be-host still links.** Depends on steps 16 and 30,
   projects/be3/plans/beui_platforms_stand_alone.md and projects/be3/plans/beui_platform_drm_split.md, which leave the
   platform adapters carrying no beui and Space in a guest. Dropping beui from be-host is not a
   goal of its own, and no work is done only for it: what beui be-host no longer uses after
   those plans goes from its dependencies, and what it still uses (its compositing pass, say)
   stays. A rule in projects/monorepo/buck/rust/layers.bzl (projects/be3/guides/repository.md) keeps
   `beui-components-*` and beui's text and fonts out of be-host and the be-host-* crates, so no
   UI is built in the host again. Touches be-host and the be-host-* crates.

   31c. **The decisions and guides.** Depends on step 31a. Rewrite
   projects/be3/decisions/beui_facade_excludes_the_engine.md (the app runtime uses beui-host's engine),
   projects/be3/decisions/app_tests_run_as_wasm_guests.md (the host's own crates paint natively) and
   projects/be3/decisions/beui_space_keeps_one_renderer_per_texture.md (the host composites Space's panels).
   Update projects/be3/guides/apps/runtime.md, projects/be3/guides/desktop.md, projects/be3/guides/running/web.md,
   projects/be3/guides/running/drive.md, projects/be3/guides/beui/space.md, projects/be3/guides/pan_and_zoom.md and
   projects/be3/guides/testing_a_gui.md.

32. **be-host knows no blocks.** Depends on step 10. What is left of the block stack in
    be-host, which links none and reaches the one its root's instance runs:
    - **`be3:root`** (`be-wasm-root-api`, `be-wasm-root-host`) speaks of blocks (`stack-start`
      is in its own terms, `StackStart`, which the root turns into the stack's, and what a host
      and the stack both say, notices, lifecycle, in-step, window state and remap runs, is
      be-wasm-host-types', the push asks' endpoints and payloads included, a shown
      notification carries only bytes the root chose for a press to hand back, `opens`, a
      kept thumbnail is offered as PNG, `offer-png`, and `open-page` opens every page one way,
      the root opening no sign-in page in a login session, `host-view.login-session`):
      `apply-settings` and `settings-writes` as the stack's settings layers, and the stack's
      saving and sync in the host's view. The root works these out itself from what the host
      offers in plain terms: the files shipped with it (step 39), the device's facts, pictures by surface,
      push payloads as bytes, URLs to open.
    - **Settings the host applies** (`src/local_settings.rs`, `src/display*`, `src/input*`): be-host
      layers them itself with be-block-content's `Layered`/`SettingsLayer`, be-block-model's
      `Document` and be-host-settings' writes, over be-block's `DisplaySettings` and
      be-block-input's `InputSettings`. The root resolves the layers and hands the host the values
      to apply, in types of a crate that is no block crate; the host keeps on the device only what
      it needs before the root runs.
    - **Crates:** besides be-host's settings (above), be-host-desktop depends on be-block,
      be-block-content and be-block-input, be-host-settings on be-block-content and
      be-wasm-stack-api, be-wasm-root-host on
      be-wasm-stack-api (the settings types). projects/be3/buck/layers.bzl's `HOST_PLATFORM`
      already keeps the rest of be-host's platform crates off `HOST_PLATFORM_DENY`; these four
      join it once clean.

    Done when: be-host and the crates it links for the platform depend on no block, type,
    server or stack crate, and `HOST_PLATFORM` names them all. Touches be-host,
    be-host-desktop, be-host-base, be-wasm-root-api, be-wasm-root-host, be-host-grants,
    be-host-settings, be-host-staged, be-host-stack, be-host-stack-instance, be-sdk-root,
    be-root.

34. **One fixture root.** be-sdk-root-testing, the root built on be-sdk-root for tests, goes.
    It keeps copies of areas be-root has (toasts, a dialog over a scrim, the lock screen, the
    statistics panel, spawning the stack and adding an account) and changed together with be-root
    in most commits that changed it, so every change to `be3:root` is made in three roots. After
    this step there are two: be-root, tested as the product, and be-wasm-root-testing, the
    minimal root that has never heard of be3, for the host's contract with any root (step 38's
    goal). Its users, each check moved or dropped:
    - **be-wasm-root-host's tests** that load it (`EMBEDDING_ROOT_WASM`, about 15): a check of
      the contract (frames and deadlines, layer lists, input in the window's points, fonts,
      pastes only while an editor has the keyboard, ops the host withholds, drawing on the host's
      device, pacing on lavapipe) moves to be-wasm-root-testing, which grows only what the check
      needs; a check of a UI area (toasts, dialogs, the statistics panel, spawning the stack)
      becomes a be-root host test, or is dropped where one already covers it.
    - **The host tests that stage it** (`a_test_root_*`, `a_press_in_a_root_window_*`,
      `a_root_draws_an_offscreen_window_*`, `a_root_opens_a_window_of_its_own_*`,
      `a_root_that_describes_a_tree_that_is_not_one_*`,
      `the_host_shows_the_cursor_the_root_asks_of_the_window_under_the_pointer`): the same split.
      Keep the checks only `shot()` makes (pixels the host composited from the root's own surface
      and an app's screen), on whichever root they move to. The assertion that be-host keeps no
      accounts of its own joins a be-root test.
    - **be-sim-host's tests** that run it (`ROOT = "be3.root-testing"`): run be-root, or
      `SimHost`'s bare root where a test checks only the trace.
    - **The web page's `linked` group** (be-wasm-root-web-testing's `run`): its checks of the root
      drawing on the page and pastes into an app and into the root's dialog move to be-root's
      `*-web-host-test`s or to the minimal root on the page. The rest of be-wasm-root-web-testing,
      the web sandbox and capabilities suite, stays.
    From now on a `be3:root` feature lands in be-root with its test, never in a fixture first;
    step 23's remaining parts land that way.
    Done when: be-sdk-root-testing is deleted, with its staging in be-host-tests', be-sim-host's
    and be-wasm-root-web-testing's BUCK; `HostTest::root` and the web page's `?root=` go if no
    test still names another root; and projects/be3/guides/testing_a_gui.md,
    projects/be3/guides/test_host.md and projects/be3/guides/apps/runtime.md say so. Touches
    be-sdk-root-testing, be-wasm-root-testing, be-wasm-root-host, be-wasm-root-web-testing,
    be-host-tests, be-sim-host, be-root.

35. **`be BLOCK host` on the root's path.** be-host-runtime is a second app runtime, native and
    outside any root, kept only for `be BLOCK host`, which runs an app's host component headless
    (projects/be3/guides/apps/runtime.md, Headless); only gem-hunt and the counter example have
    one. Either `be` runs the root without a UI (step 10's `root::run_background`, over
    be-wasm-root-host and the sandbox, as be-host does), whose block stack's instance opens the
    host component as be-root opens any editor, or, if hosted blocks are dropped, `be BLOCK host`
    goes with them. Done when: be-host-runtime is deleted and nothing runs an app but a root.
    Depends on step 10. Touches be-tool-cli, be-host-runtime, be-wasm-root-host, be-root.

36. **Host tests on one backend, but the desktop's.** be-host-tests runs a host in process on the
    test host (projects/be3/guides/test_host.md) unless a test asks for `Options::gpu` (13 tests,
    for `shot()` and textures) or `Options::desktop` (20, the compositor and real program
    windows), which start a be-host process; to keep those starts cheap be-host runs several test
    sessions in one process (`BE3_HOST_SESSIONS`, be-host's `src/sessions.rs`, be-tool-drive's
    `src/shared.rs`), so all of be-host must let go of per-process state between sessions
    (`forget_last_session`). Give the in-process host lavapipe under `Options::gpu`, keeping it
    deterministic (the paced GPU, `be_wasm_gpu_host::Gpu::pace`), and move the GPU tests onto
    it; then, if the desktop tests' process starts cost little measured as
    projects/be3/guides/performance.md says, delete the shared sessions, so a be-host process is
    always one session. Done when: only `Options::desktop` starts a be-host process, and the
    shared sessions are gone or the measurement says why they stay. Touches be-host-tests,
    be-sim-host, be-host, be-tool-drive.

37. **Editor tests on the test host.** be-sdk-test (`BeuiTest`) fakes a host around one editor in
    process: a block store and session of its own (`src/store.rs`), fetches, sound and
    the link between devices, each a copy of what the stack's instance and be-sdk-root do, which
    changes in the app protocol or the type protocol must keep in step. Once step 32 leaves the
    block stack the instance's alone, measure an editor test on the test host instead: a bare
    root (`SimHost`) embedding the one app, the stack's instance and its type modules, and
    be-server in memory, in rounds. If a test costs about what it does now, `BeuiTest` keeps its
    API and runs there, and the fakes go; if not, write down why in a decision and keep them.
    Done when: one of the two. Depends on step 32. Touches be-sdk-test, be-sim-host, be-sdk-root.

39. **No staged modules.** The host should know one module, the root it is started with, and the
    libraries that one links. Today it knows every app: be-host-staged reads their manifests, and
    `be3:sandbox` spawns by app id and module name (`source.app`, `source.type-module`) through
    loaders the host plugs in (`Loader`, `Spawnable`, `staged_app`, `worker_file`). Instead a
    guest spawns only a module it holds, whatever file, download or generator its bytes came from:
    - **Files.** The host offers the root the files shipped beside it, read by path, and knows
      nothing of what they are. Finding apps, reading manifests, and what a worker, a type module
      or an app's data is called become the root's.
    - **One source.** `compile` takes a module's bytes and the modules of the libraries it links,
      and `instance` takes the module it answered. Whether an instance is a pure guest (no clock,
      seeded randomness, as type modules are) is its config's to say, not its source's, and
      `MODULES_ARE_GRANTED_NOTHING` goes: a module from bytes may be granted what any other is.
    - **Handing modules down.** A spawner may hand an instance a module it holds. The root hands
      the block stack the type modules it runs, and an app its own workers.
    - **What must not get worse:** a module or library is still compiled once per process
      natively, by its hash; the page's thread neither compiles nor copies large modules, and
      browsers keep their compile cache, which `compileStreaming` from a URL gives today. Settle
      how bytes reach an instance's worker, and who trims libraries to what the apps import
      (`staged_module` reads every manifest for it), and measure start-up and memory before and
      after (projects/be3/guides/performance.md).

    Done when: `be3:sandbox`, be-wasm-host and be-wasm-sandbox-host have no staged source or
    loader, be-host and its platform crates link neither be-host-staged nor be-sdk-manifest, and
    projects/be3/decisions/a_root_is_a_staged_app_flagged_root.md is rewritten or removed. Touches
    be-wasm-sandbox-api, be-wasm-sandbox-host, be-wasm-host, be-wasm-guest-host,
    be-wasm-root-api, be-wasm-root-host, be-host, be-host-staged, be-host-stack,
    be-host-stack-instance, be-block-type-host, be-sdk-root, be-root, be-sdk-worker.

40. **One sandbox, the root's included.** Any guest may spawn others with the permissions it holds
    or fewer, and the root is no exception: it only holds the most
    (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md). Today
    be-wasm-sandbox-host's `Server` has two kinds: the root's (`new`, `with_display`,
    `set_capabilities`), and that of any instance the root granted the sandbox (`granted`), which
    compiles modules and spawns the staged ones its grant names, but grants what it spawns
    nothing.
    - **One `Server`**, made from what its guest holds. A grant asked for a child is checked
      against that: the same or narrower (a directory within the spawner's own, an extension
      without its shell part), or the spawn is refused. The host gives the root its set, and no
      code asks whether a guest is the root, an app or the stack.
    - **Everything an instance may do is in that set:** drawing on the host's device, and its
      memory and number of instances, which a child's come out of, so `WORKERS` and
      `WORKER_MEMORY_LIMIT` hold for the root too. The sandbox itself is a grant too.
    - **Taking back** a grant from an instance takes it from every instance below it that holds it
      through that one.
    - `be3:root` is no part of the sandbox: it is how the host and its root run a frame. How an app
      shows what a child it spawned draws is step 43's.

    Done when: `Server::granted` and `GRANTS_NOTHING` are gone, and one set of tests runs against
    the sandbox of a root, an app and an app's child alike. Depends on
    step 39. Touches be-wasm-sandbox-api, be-wasm-sandbox-host, be-wasm-capabilities-host,
    be-wasm-capabilities-shim, be-wasm-root-host, be-host, be-sdk-root.

41. **A grant served by a sibling.** Depends on step 40. The design is
    projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md (The editor as a
    grant). `be3:sandbox` grants an instance an interface that another instance of the same
    spawner serves, whichever guest the spawner is. The host routes that interface's frames
    between the two channels, natively, under sim (in the rounds, held and traced as any frame)
    and on the web (a message port between the two workers). Revoking it ends what it holds open
    at both ends, and either instance stopping revokes it. Done when: step 40's tests, run against
    every spawner, have one instance serve another's calls with the spawner in no frame's path,
    and revoking it ends a pending call at both ends. Touches be-wasm-sandbox-api,
    be-wasm-sandbox-host, be-wasm-capabilities-host, be-wasm-capabilities-shim,
    be-wasm-guest-host and be-sim.

42. **The editor as a grant.** Depends on step 41. The stack's instance opens an editor by the
    root granting the app an `editor`, whose content the instance serves. It is the handle
    projects/be3/plans/a_smaller_app_protocol.md step 1 moves every per-editor call under.
    `stack.open-editor`, `stack.forward`, `stack.forwarded`, be-host-blocks' `Forwarded` and
    be-wasm-ops' `RELAYED_BIT` go, and
    projects/be3/decisions/a_roots_embedded_editors_are_served_by_the_stacks_instance.md is
    rewritten. Done when: no frame of an editor's content reaches the root, and closing an editor
    revokes its grant and ends what was open under it, with a test. Touches be-wasm-root-host,
    be-sdk-root, be-root, be-host-stack-instance, be-host-blocks, be-sdk-app-host and be-sdk.

43. **The surface as a grant.** Depends on step 42. The root grants an editor its surface (screens,
    frames, presents, input) under its handle and grants a headless editor none, and what names
    headless in the app protocol goes. A guest narrows the surface it holds to a region of its view
    and grants it to an instance it spawned, which the root then serves directly; the layer list
    names that instance's textures as it names an app's. Done when: a headless editor's calls of
    the surface are refused, and an app shows what a child it spawned draws, with input reaching
    the child, each with a test. Touches be-wasm-sandbox-api, be-wasm-sandbox-host, be-lib-layers,
    be-sdk-root, be-sdk-app-host and be-sdk.

38. **Audit.** Depends on every other step. Check the goal, not a list: be-host knows nothing of
    blocks or of be3. It opens a window and runs the root wasm; its job is to run a wasm file
    and give it the system functions it needs: opening windows, spawning other wasms with the
    access each is granted, and the like. Read be-host and every crate it links, and the host's
    interfaces to its guests (`be3:root`, `be3:sandbox`, the capabilities), and ask of each part
    whether a host that runs any root, one that never heard of be3, would have it. Whatever
    would not is a finding, whether or not an earlier step named it. Done when: each finding has
    a step of its own here, and those steps have landed, or the audit finds nothing and the plan
    is removed.
