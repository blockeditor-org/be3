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
  opening URLs, push and notifications, sound output as PCM (step 29), password checks (PAM),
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
place. The host hands the root the platform's raw input for each window, timed on the frame clock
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
`timers`, `files`), the sandbox for type modules, and the platform's extensions. Only the root's
sandbox grants; an app's workers are granted nothing (`APPS_GRANT_NOTHING`) until one first needs a
grant, when the rule that a spawner grants only what it holds reaches them. On the web instances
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
- **Sound** is PCM output from the host, decoded in guests (step 29); hardware video
  decoding into textures, if it comes, stays in the host.
- **Memory:** the root decides which idle apps to stop; the host enforces hard limits
  (`APP_MEMORY` per instance) and reports memory pressure (`host.memory-pressure`).
- **The HTML core:** on the web the root and shell still draw to canvases. Moving them onto
  beui's HTML core (projects/be3/VISION.md) is left to a later plan.

## Steps

Each step lands on its own.

6. **The switch on the web.** be-root reaches the instance on the page as natively (the page
   offers `host.stack-start`, `src/root/page.rs`), and be-host's page under the root runs no stack
   of its own. On the web a page opens only
   within a press, so the root drops the stack's sign-in pages there and the person presses Open
   browser. The page's pushes (`src/web_push.rs`) go through the root's `push-asks`,
   `answer-push` and `sync-push` (`src/root/push.rs`, through `RootShell`'s push relay, as
   Android's), and a link the page was opened at reaches it as `core-command.open-link`.
   Done when: the root's web host test scripts pass. Touches be-host (`src/root/page.rs`,
   `src/web_push.rs`), be-root, be-host-core.

9e. **Seal a long text incrementally.** A save hands back the parts that did not change
    (`BlockContent::saved`), but finding them costs the whole text: `Document::to_parts`
    re-encodes the document and content-chunks and hashes all of it at every seal, and search
    (`Document::text_parts`) chunks and hashes the text again, so a seal of a text of a
    megabyte costs that much CPU in its type module, which free-running frames show as about
    twice the frames a key takes to settle. Keep a `Text` field's chunk boundaries and part
    hashes with the document, and after an edit re-chunk only from the boundary before it to
    the first boundary after it that matches the old ones (content-defined boundaries depend
    only on nearby bytes), so a seal and a reindex cost the edit, not the text. Done when:
    sealing after a keystroke into a text of a megabyte chunks and hashes about one part.
    Touches be-block-model (`parts.rs`), be-type-text.

10. **Without a UI.** be-root runs without a UI where its host says so (`host.background`), and
    Android's push receiver asks the stack's instance through it (`android_push::ask`): through
    the activity's root while it runs, else a root run without a UI for the ask
    (`root::run_background`). Left:
    - Memory. be-sim-host's
      `be_root_run_without_a_ui_answers_the_platforms_push_asks_through_its_instance` peaked at
      581 MB resident for the whole test process (be-host, be-root, the instance signed in, and
      the test's server), against 613 MB for be-root's account picker with its UI in the same
      harness. The guests' wasm memories are small (the root 13 MB, the instance 4 MB,
      `be3.workspace-ui` 1.3 MB): be-host's own process dominates (the compiled modules, the
      test's server and binary). Measure a run without a UI on its own, without the test's
      server, and bring down what dominates; a root run without a UI also spawns
      `be3.workspace-ui` (the session's editor, or a host component), which it should not.
    - An endpoint the instance kept is registered once, as the distributor gives it
      (`set-push-address`); the server keeps it per organization, so the instance should
      register it again as each organization opens (the native own UI did, `sync`): on
      `PushSync::Again`, which Android's host now ignores, or in the instance itself.
    - Background sync has no caller until a platform schedules one.


23. **The root opens OS windows and offscreen windows.** The root has the host's one window today.
    `be3:root` gains window requests and reports (`WindowRequests`, `WindowReports`): the root opens
    a window per display, floats dock tabs out and lets popups escape their window, and opens
    offscreen windows the host composites into a texture. With them, a lock layer per window or
    display, each its size; a floating window kept within the work area of the display it is on,
    not the view it opened from; an `at-pointer` window opened at the pointer as the window it was
    last seen in saw it, in desktop points (`Opener::pointer` is noted only for the main window in
    `Root::input`); intercepted chords per window; and files dragged from outside
    named by the window they are over (beui's `Incoming::FileDrag`, `Program::file_drag` and
    be-host's `Taken::Files` name none, so the host hands the root every drag as its main
    window's). be3:root's frame names
    windows by id rather than the host's one window (`FrameRequest::window`). An offscreen
    window's texture is composited only when it has damage and handed back by handle on the
    host's device. Done when: a root test opens a second window, draws a layer list into it and
    closes it, natively; and one opens an offscreen window, draws an app's surface into it and
    reads the texture back. Depends on projects/be3/plans/beui_platforms_stand_alone.md, steps 1 to 6 (the
    window vocabulary in the API crate, and the platforms turned around), so the root's window
    interface is that contract. Touches be-wasm-root-api, be-wasm-root-host, be-sdk-root,
    be-root, be-host's `src/root*`.

24. **What the root's own documents and frames still miss.**
    - A `BeuiSurface` draws each frame of its document whole (`Repaint::Region` of the surface), not
      by its damage: it keeps no record of which older frame its texture holds.
    - The frame clock measures no composite time under the root (`FrameClock::settle` is never
      called natively), so its deadline assumes the default.
    - Running Apps lists no runtime's surfaces, which the root does not know.
    - Block Stack State shows `PANEL_NOT_DRAWN`: its lines come from the instance natively.
    - A child's place shows what lies under its placer, not a backdrop, until its app first draws
      it and in the room it grew into before its app draws there again: be-host fills each placed
      view's rect with the backdrop its app reports under its children (`Backdrop` in
      `compositor/app_view.rs`), and one not drawn yet with its placer's. Settled frames match,
      so no painting of a whole window shows it. The fill belongs on the child's layer, as one a
      nested placer's layer cannot cover: a fill color on `be_lib_layers::Layer`, under its
      surface over its clip; a layer for a child before its app draws, which needs one with a fill
      and no surface; and that fill in be-host's wgpu compositor (its quads have no solid color
      yet), in beui-root-painting's `compose` and in the web host. Demonstrate it with a painting
      `compose` makes of a layer whose surface is smaller than its fill.

26. **The editor as a grant.** Write the design note
    projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md has as "Under study": an
    editor's frames, rendering and input as a grant the root hands an app, its grants per editor
    rather than per instance, and whether claiming an app's direct calls from the frames the root
    forwards comes back with it. It would restore what grants per instance lost: a revision
    preview's editor in a granted instance makes published calls be-host's runtimes refuse it, and
    every editor in the shell's instance gets the shell's watches and calls (`platform_grant`'s
    shell flag). Done when: the decision records what was decided, and later steps are added here.

27. **Granting and revoking while an instance runs.**
    (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Required"). The sandbox API
    grants and revokes an interface on a running instance; the root keeps each instance at the
    union of its open editors' grant sets (session editor, tab, preview, shell, headless), limited
    to what the person approved for the app; revoking ends the grant's watches and pending calls.
    An app open only as a preview then holds no published calls, and the shell's grants go once no
    shell editor is open. Done with tests in be-wasm-sandbox-host and be-sdk-root. Touches
    be-wasm-sandbox-api, be-wasm-sandbox-host, be-wasm-host, be-sdk-root, be-host-grants'
    `platform_grant`.

29. **Sound as PCM, decoded in guests.** `be3:capabilities` gains sound output
    as PCM streams, granted as the network is; decoding (rodio and symphonia in be-host-audio) moves
    into a guest library apps link, and the root's PlayAudio relay (`host.play-audio`, `host.audio`) goes. Natively over cpal, on
    the web over Web Audio from the worker. Done when: an app plays a sound through the capability in a
    test on Linux; be-host-audio keeps only output.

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

   31b. **The block stack leaves be-host's page.** be-host links no be-host-runtime, be-host-core
   or be-host-blocks, and finds its staged apps (be-host-staged), writes its settings
   (be-host-settings) and grants its instances (be-host-grants) without the stack; natively it
   links be-host-stack only through be-host-desktop (step 31d). The native stack runner stays
   for `be` and be-host-stack's own tests. Left is the page, with step 6: the rest of the web
   host's worker (`be-worker.js`, `be_worker_run`, `host_worker.rs`, `host_files.rs`'s keeper,
   which the stack's own files replace), and be-host-stack's page build (`web.rs` and its
   crate-wide dead-code allow), once be-host-desktop no longer links the stack either. Done
   when: be-host's page links no be-host-stack. Touches be-host, be-host-stack.

   31d. **Programs' files and input remaps through the root.** A bug as well as a link: since
   the switch no stack runs in be-host's process, but be-host-desktop still asks one there, so
   both quietly get nothing, and no test covers either. A block opened in a native program
   (`programs.rs`: `be_host_stack::plain_file`, `from_file`) is never read, and what the
   program saves is refused as "not on this device yet"; the input remap block
   (`remap/linux.rs`: `hold`, `content`, `ChangeWatch`) is never read. The host asks the root
   for a block's plain file and hands it back what the program saved, and hears the remap
   block's content, as it does the push and thumbnail calls: the root asks the stack's
   instance. Done when: a test opens a block in a native program, reads it and saves a change
   back, and one has a remap block read and applied; be-host-desktop depends on no
   be-host-stack. Touches be-host-desktop, be-host (`src/root*`), be-wasm-root-api,
   be-wasm-root-host, be-sdk-root, be-root, be-host-stack-instance.

   31e. **Serving's tests.** Step 16 deleted be-host-runtime's own serving with its tests (git
   9dfcaad4 and 4d488f92), and the ones about what an editor is served of its blocks have no
   counterpart on be-host-blocks' `Serving`, which the stack's instance serves its editors
   with: an editor sent its snapshot and then operations, reading and editing a block it
   watches, a block's head and history watched, members and their names, an author removed or
   access revoked with a publish, an editor whose access crosses Join opening again as the
   other kind, a restarted app sent its content, blocks and watched values again, a block named
   after its content, a tentative gesture written when it commits, an earlier replica resuming
   from a snapshot, revision history editors that mutate no block. Port each that still holds
   to be-host-blocks' tests or the stack's instance's (be-host-stack's `in_a_guest`); the ones
   about views, frames, keys and windows were the own UI's and stay gone. Touches
   be-host-blocks, be-host-stack.

   31c. **The decisions and guides.** Depends on steps 31a and 31b. Rewrite
   projects/be3/decisions/beui_facade_excludes_the_engine.md (the app runtime uses beui-host's engine),
   projects/be3/decisions/app_tests_run_as_wasm_guests.md (the host's own crates paint natively) and
   projects/be3/decisions/beui_space_keeps_one_renderer_per_texture.md (the host composites Space's panels).
   Update projects/be3/guides/apps/runtime.md, projects/be3/guides/desktop.md, projects/be3/guides/running/web.md,
   projects/be3/guides/running/drive.md, projects/be3/guides/beui/space.md, projects/be3/guides/pan_and_zoom.md and
   projects/be3/guides/testing_a_gui.md.

32. **be-host knows no blocks.** Depends on steps 6, 10, 31b and 31d. What step 31b leaves of the
    block stack in be-host after the stack runs only in its instance:
    - **`be3:root`** (`be-wasm-root-api`, `be-wasm-root-host`) speaks of blocks: `stack-start`
      (`StartConfig`: the dev workspace, staged apps, device class and name), `apply-settings`
      and `settings-writes` as the stack's settings layers, the thumbnail calls
      (`offer-thumbnail`, `ThumbnailRead` from be-wasm-stack-api, `KeptThumbnail`,
      `ThumbnailAnswer`), the push asks (`push-asks`, `answer-push`, `sync-push`,
      `PushAnswer::NoAccounts`), `open-page`'s `sign-in`, and the stack's saving and sync in the
      host's view; be-wasm-root-host depends on be-block and be-block-content. The root works
      these out itself from what the host offers in plain terms: staged modules by name, the
      device's facts, pictures by surface, push payloads as bytes, URLs to open.
    - **Settings the host applies** (`src/local_settings.rs`, `src/display*`, `src/input*`): be-host
      layers them itself with be-block-content's `Layered`/`SettingsLayer`, be-block-model's
      `Document` and be-host-settings' writes, over be-block's `DisplaySettings` and
      be-block-input's `InputSettings`. The root resolves the layers and hands the host the values
      to apply, in types of a crate that is no block crate; the host keeps on the device only what
      it needs before the root runs.
    - **App discovery** (be-host-staged: `discovery`, `staged_for_instance`,
      `host_block_types`): the host finds and loads a staged module by name; what a manifest
      says, and which block types the host provides, is the root's.
    - **Grants and the desktop** (be-host-grants' `platform_grant`, `published::run_as_desktop`): the root decides what each instance it spawns is granted, from the app's
      manifest; the host serves the interfaces granted.
    - **The rest:** be-block-commit's `pin_now` (`src/frame.rs`), be-block's `DeviceClass` and
      `THUMBNAIL_PIXELS`, be-block-client's `net::Native` as the network capability,
      be-block-protocol's `PushMessage` (`src/web_push.rs`).
    - **Crates:** be-host-desktop depends on be-block, be-block-content, be-block-input,
      be-block-type-host and be-host-stack (be-host-stack until step 31d), be-host-base on
      be-block-protocol and be-block-sqlite-schema, be-host-staged on be-block, be-block-content,
      be-block-input, be-block-repository and be-block-store, and be-host-settings on
      be-block-content.

    Done when: be-host and the crates it links for the platform depend on no block, type,
    server or stack crate, and a rule in projects/monorepo/buck/rust/layers.bzl keeps it so (the `be-host` family
    holds the stack's crates too, so the rule names the platform's crates). Touches be-host,
    be-host-desktop, be-host-base, be-wasm-root-api, be-wasm-root-host, be-host-grants,
    be-host-settings, be-host-staged, be-host-stack, be-host-stack-instance, be-sdk-root,
    be-root.

33. **Audit.** Depends on every other step. Check the goal, not a list: be-host knows nothing of
    blocks or of be3. It opens a window and runs the root wasm; its job is to run a wasm file
    and give it the system functions it needs: opening windows, spawning other wasms with the
    access each is granted, and the like. Read be-host and every crate it links, and the host's
    interfaces to its guests (`be3:root`, `be3:sandbox`, the capabilities), and ask of each part
    whether a host that runs any root, one that never heard of be3, would have it. Whatever
    would not is a finding, whether or not an earlier step named it. Done when: each finding has
    a step of its own here, and those steps have landed, or the audit finds nothing and the plan
    is removed.
