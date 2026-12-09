# The host as a platform adapter

Depends on: none at the plan level; see each step.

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
- A feature is built once against the host's contract rather than once per platform: be-host is
  the operating system and be-root the app, compiled once and the same everywhere, so the app
  holds no platform-gated code and no feature has a second implementation for one platform.

This plan adds no security boundary. Every guest is trusted, as every app is today
(decisions/plugins_are_trusted_for_now.md), and the host keeps only the per-app rules it already
enforces (guides/apps/host_services.md), such as a revision history editor being unable to change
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
(decisions/a_root_is_a_staged_app_flagged_root.md), linked against beui as an app is
(decisions/a_root_links_beui_as_an_app_does.md); be-root (`crates/be-root`) is the real one, on
be-sdk-root and be-sdk-beui-root. guides/apps/runtime.md says how the host runs it.

Where it stands:

- be-root is be-host's default natively: `--root=APP` names another root and `--own-ui` runs
  be-host's own UI (`src/ui`, `src/compositor`), which stays only for the host tests not yet moved
  and goes with step 16. On the web the page runs be-root unless `?root=none` asks for the own UI.
  Android runs be-root too.
- The root reaches the block stack through the stack's instance
  (`crates/be-host-stack-instance`, `be3:stack`; `Reach::Instance`), which be-host grants the
  network, timers, files and type modules (natively `src/root/window.rs`, on the page
  `src/root/page.rs`), and be-host keeps the platform alone (`src/host_platform.rs`).

## What the host keeps, and what moved into the root

The root (be-root, over be-sdk-root, be-sdk-beui-root and be-sdk-app-host) holds the compositor:
app views and the children they place, anchored views, the desktop's floating windows
(be-sdk-window-stack), the camera of pan-and-zoom editors
(decisions/a_roots_camera_is_the_host_camera_for_its_editors.md), the palette, the focus and F6
between surfaces, routing input (Input, below), pacing and settling its apps, grafting their
accessibility trees, and every piece of the host's UI: the lock screen, onboarding and accounts,
dialogs, toasts, the menu and the host panels. These moved; be-host's own copies of them in
`src/ui` and `src/compositor` serve only `--own-ui` until step 16 deletes them.

What be-host keeps once `src/ui` and `src/compositor` are gone:

- The platform adapters: winit, DRM, Android and the web page, with window state, input
  normalization, the clipboard, IME and file drags. Today they are beui's runner
  (`beui_host_window::run_program`, with `RootShell` as the program, handing the platform's raw
  input to the root through beui's `Program::input`); plans/beui_platforms_stand_alone.md leaves
  them carrying no beui.
- Compositing the layer list the root answers each frame (The layer list, below): natively a
  wgpu pass that draws each layer's texture as a quad (`beui::native::compose`, in
  `src/root/window.rs`, redrawing only the area that changed), on the web a canvas per layer in
  `#layers`, placed and stacked by CSS (`src/root/page.rs`, be-host-runtime's `canvas_style`).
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
- Through `be3:root` to the root alone: the screen lock and its power actions, keeping display
  settings, the clipboard, notices, file dialogs, the fonts, the preferences, the lifecycle.
- The AccessKit platform adapters, fed the one tree the root publishes (`frame-done.accessibility`),
  with actions handed back to it (`input.act`).
- drive's socket and the clock controls (`clock`, `hurry`, `pause`, the pinned wall clock) and the
  platform's commands (`shot`, the dialogs drive stands in for); `tree`, `find`, `paint`,
  `settle` and the rest reach the root.
- OS desktop integration: be-host-wayland, be-host-services and be-host-win32*, and the login
  session.
- Later, OpenXR (step 30).

Under `?root=none` and `--own-ui` it keeps `HostCore`'s block stack for be-host's own UI; step
31b removes what is left of it.

The host has no text and no fallback UI of its own. A window opens at once and shows a plain
background colour until the root commits its first frame. Where be-host already owns what the
screen shows before then, it keeps that instead: on Android the splash screen, held by
`MainActivity` until the root's first frame shows something (`rootShown`); in the login session
what the display showed; on the web DOM text while the root loads. A root that fails before its
first frame closes the window, and be-host exits saying why.

## The root guest

The root guest is the app. If it traps, be-host exits as it would on a panic. Apps below the root
are restarted by the root.

The host calls it inline on its frame thread (`be3:root`, `crates/be-wasm-root-api`;
`crates/be-wasm-root-host`'s `Root`). Its frame export is resumable: inside, the root writes async
Rust that awaits its children's commits and races them against `host.deadline`; a step that
leaves the frame unanswered is `Pending`, and the host steps it again as its instances answer or
the deadline passes, so a child the root resized or moved is drawn in its new place in the same
frame, as guides/apps/runtime.md (Settling) says. The engine needs no async support, so this works
on V8 natively and on the page's main thread alike. Natively a host frame may step the root more
than once (`RootShell::frame`, `ROOT_PASSES`) so what the host serves after the root's frame
reaches an app in the same frame; the page does not yet (step 15).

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
root's `instance` handle), surfaces the host owns such as program windows (`Host`), and later web
documents (iframes).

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
as beui routes inside a document (decisions/beui_hit_areas_are_declared.md; guides/beui_keyboard.md,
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
(guides/pan_and_zoom.md, Gestures), each surface told the modifiers held before a press or a
wheel reaches it, a press holding the pointer until every button lifts, keys to the focus but the chords
the root intercepts (be-host keeps no list of them), a key's release where its press went, the
pointer lock only for the focused surface, a press handed to its placer (`pan_drag()`), and drag
and drop between surfaces as a session the router owns.

After a resize, input is routed against the list drawn at the old size until the next frame
draws, though a press already held still reaches its holder.

A future note, for real web views as cross-origin iframes: a parent can neither intercept nor
deliver again an event inside one, so an iframe gets the real events the user started (which the
browser grants rights from: fullscreen, the clipboard, sound) only if the page itself routes to it
by the layer list's areas rather than relaying copies through `postMessage`. A focused iframe then
keeps its keys, so the root's chords reach it only once the user presses outside it. An iframe in a
pan-and-zoom editor sits under a shield the host lays over it, which a tap lifts and a press
outside puts back.

## The sandbox API

`be3:sandbox` (`crates/be-wasm-sandbox-api`; guides/apps/runtime.md, Backends) compiles modules
and spawns instances of staged apps or of modules from bytes, each with a channel that speaks the
app protocol; on the web each instance is a Web Worker and nothing compiles synchronously on the
page's thread. Guests run on V8 natively and in the browser (decisions/guests_run_on_v8.md), so a
guest that must be deterministic stays on wasmi (the Games app's tabletop-host).

Grants are interfaces a spawner hands its child
(decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): the capabilities (`net`,
`timers`, `files`), the sandbox for type modules, and the platform's extensions. Only the root's
sandbox grants; an app's workers are granted nothing (`APPS_GRANT_NOTHING`) until one first needs a
grant, when the rule that a spawner grants only what it holds reaches them. On the web instances
are granted everything but the platform's extensions, which the web host offers none of yet, so
an app that names one runs without it, as natively where the host offers nothing of it; the sandbox is served in the
granted instance's worker as natively on its thread
(decisions/a_web_instances_capabilities_are_served_in_its_worker.md).

## The block stack

The block stack is an instance the root spawns (decisions/the_block_stack_instance_serves_its_editors.md):
`crates/be-host-stack-instance`, a staged guest of be-host's own flagged `"stack": true`, granted
files (`files("stack")`), timers, the network and the sandbox for its type modules. It runs the
worker and the reader on one executor, its core (be-host-core: accounts, keys, organizations,
sessions and profiles, invitations, contacts, agents) and the serving of every editor
(be-host-blocks' `StackEditors`), and exports `be3:stack`. The root relays an editor's frames to
it structurally; the stack keeps every per-app rule. `Seen` never crosses: what crosses is
`core-view`, `saving`, the notices, the settings, the platform services its editors ask for, and
the editors' frames. Neither the root nor the stack ever spins or waits
(decisions/guests_are_single_threaded.md).

- **Its data:** the instance owns its own directory and its `accounts.sqlite3` from the switch.
  Nothing is carried over from be-host's data directory: whoever has old data deletes it, as for
  any format change (guides/frozen_formats.md). The stack's directory is the host's alone, never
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
- **Sound** is PCM output from the host, decoded in guests (steps 28 and 29); hardware video
  decoding into textures, if it comes, stays in the host.
- **Memory:** the root decides which idle apps to stop; the host enforces hard limits and reports
  memory pressure (step 25).
- **The HTML core:** on the web the root and shell still draw to canvases. Moving them onto
  beui's HTML core (VISION.md) is left to a later plan.

## Steps

Each step lands on its own.

6. **The switch on the web.** be-root reaches the instance on the page as natively (the page
   offers `host.stack-start`, `src/root/page.rs`), and be-host's page under the root runs no stack
   of its own (`be-worker.js`'s stack serves only `?root=none`). On the web a page opens only
   within a press, so the root drops the stack's sign-in pages there and the person presses Open
   browser. The page's pushes (`src/web_push.rs`) go through the root's `push-asks`,
   `answer-push` and `sync-push` (`src/root/push.rs`, through `RootShell`'s push relay, as
   Android's), and a link the page was opened at reaches it as `core-command.open-link`.
   Done when: the root's web host test scripts pass. Touches be-host (`src/root/page.rs`,
   `src/web_push.rs`), be-root, be-host-core.

8. **Remove `Reach::Host` and the `be3:root` twins.** Depends on step 6. be-root holds
   the `Stack` directly: `Reach`, `reach()` and `reach_through`'s `Host` go, and `be3:root` loses
   `saving`, `ask-core`, `make-secret`, the editor calls, the block reads (`block-types`,
   `find-blocks`, `block-names`, `open-block`, `thumbnail`, `keep-thumbnail`), `host-view.stack`,
   `host-view.hosting` and `host-command.stop-hosting`, which be-wasm-root-host stops serving. Rewrite
   decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md as the stack's
   instance serving them. Touches be-sdk-root, be-root, be-wasm-root-api, be-wasm-root-host,
   be-wasm-stack-api, be-host.

9. **Smaller updates.** Within the instance the reader reads the worker's
   `Seen` on its own thread, so the postcard handover and its diff (`seen::publish`, `Handover`)
   go for the guest; only native be-host's own stack keeps them until step 31b. Across to the root,
   `core-view` is built only when the stack or an area changed and is split into a watch per area,
   as `saving` is, so a keystroke sends no account or session. The same holds for everything that
   crosses between the root and the instance, editors' frames included, not only `core-view`: an
   update sends whole what is not a persistent map, and a map's changed entry whole (an open
   block's `Content` on each of its edits, the outbox and the owing lists on each change, an
   editor's queued frames), so send content as its edit (the block's own operations or a byte
   delta), or keep a value's `Arc` identity across updates so one not replaced is never sent
   again. Measured by be-host-tests'
   `what_a_keystroke_sends_across_does_not_grow_with_the_texts_length` (the bytes each paced
   guest sends by method, `Rounds::sent`), per key into a short text and into one of a
   megabyte, each key settled and so sealed: the text's type module's `publish` sends 0.4 and
   18.7 KB (one changed part, `BlockContent::saved`) and its `search-text` 45 bytes and 22.5 KB
   (a document per part and per seam, `TextBlock::search_text_in`), which the test asserts stay within a
   part or two of each other; the text editor's `laid_out` 2.1 and 3.2 KB (its accessibility
   tree as what changed, the text area's value as its edit, `SentTree`), which it asserts too;
   the root (counted under `root`, `sent_inline`) answers `frame` with 1.7 and 2.7 KB, its
   layer list and input method area sent only when they change (`frame-done.layers`,
   `ImeShown`): the rest is that settling a key into the long text takes about twice the
   frames when they run freely; under `step on`, which the test measures with, a key takes
   the same frames into both (2 each), which it asserts. Between the root and the stack's instance it is flat too: the stack's `forwarded` 7.3
   KB, its `in-step` 2.9 KB and the root's `instance.send` 10.3 KB in both, and `core` sends
   nothing a key. What is left of the step is the instance building the whole `CoreView` (and
   `be_host_stack::unsent()`) and comparing it at every step, and a change of one area
   sending them all. Done when: the instance builds an area of the core view only once
   what it shows changed, and sends it as a watch of its own. Touches
   be-host-stack, be-host-core, be-wasm-stack-api, be-sdk-root, be-root.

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

15. **The web on the root alone.** Depends on step 6.
    - The root's canvases follow the host's present, not the root's frames: an app's worker
      shows a present in its canvas as it makes it, before the host shows the layer list that
      places it.
    Touches be-host (`BUCK`, `src/root/page.rs`, `web-test/`), be-root, be-wasm-root-host's
    `web.rs`.

16. **Delete be-host's own UI.** Depends on step 15. Delete `src/ui`,
    `src/compositor`, `--own-ui` and `?root=none`, `Options::own_ui` and
    `HostTest::own_ui_device`, `HostCore` with what only it reads of the platform (`Platform::dev_workspace_handed`) (the own UI lands no file dropped on the window: be-host-runtime's `input.rs` no longer reads one), the own UI's twins of root tests (`..._in_the_hosts_own_ui`,
    `the_add_menu_takes_the_pointer_over_the_splitter_beneath_it_under_the_hosts_own_ui`,
    `be_host_stops_an_app_that_describes_a_tree_that_is_not_one`, each with its counterpart under
    the root) and src/ui's component tests (`ui/tests`,
    `ui/lock/tests`, `ui/keep_changes/tests`, `ui/saving/tests`, `ui/onboarding/tests`,
    `ui/organization/tests`, covered by be-root's). The counterparts drop their
    `be_root_in_place_of_the_hosts_ui_` prefix. be-root's copies go to one: `SlowSave` and the
    memory graph, be-root's `host_rows` (a copy of `HostActions`), and be-root's `panel_glyph` with
    be-sdk-shell's `panel_icon`. be-root-accounts-ui's `AccountsScreen` and `ErrorText` move into
    a crate named for the root. be-host stops offering Space (`BEUI_LAYERS=space`) and its three
    Space host tests go; Space stays in beui-demo until step 30, and guides/common_commands.md,
    guides/running/drive.md and guides/beui/space.md say so. Rewrite:
    decisions/pan_and_zoom_camera_belongs_to_the_host.md,
    decisions/beui_product_specific_components_live_in_the_product.md (`LockScreen`,
    `KeepChanges` and the notices live in be-root),
    decisions/app_frames_split_into_layout_and_present.md (the root runs the rounds) and
    decisions/host_startup_overlaps_app_loading.md (with step 25). Touches be-host, be-host-tests,
    be-root, be-sdk-shell.

17. **Children under the root.** In two parts, each an agent session of its own.

   17a. **An app's picked file streams into the store.** be-sdk's file picks
   (`Host::pick_file`, relayed through the root's `host.pick-file`) still hand an editor the
   picked file's bytes,
   read whole and copied through the root's memory into the app's, as a dropped file was before
   it went by an id. Read a picked file as a dropped one is read (`host.read-dropped` and
   `stack.store-dropped`): staged as a part of the picking editor's block under that block's key,
   pinned in its open replica, and handed to the editor as a stored file (be-sdk's
   `DroppedFile`), whose child's first write reseals it under its own key a piece a step.
   Done when a host test picks a file of 32 MiB into a canvas with the stack's and the root's
   longest steps within a small factor of a small file's.

   17b. **A web view placed as a child is shown.** be-sdk-root's `children.rs`, be-wasm-root-api,
   be-host's `src/root*`, be-host-blocks' `serving`: a `ChildContent::WebView` is placed as
   nothing (`NOT_SHOWN_YET`), and an editor's `web-view.new` fails (`web_view_new`), under the
   root as under be-host's own UI, which shows none either. It needs a web view the host owns
   and draws into a surface of its own, opened as the editor asks (`ShellCall::WebViewNew`) and
   answered with its events, and placed by `Children::layers` as a program window is
   (`Surface::Host` at its place, within its clip, taking the presses there, the keyboard by
   `keyboard-ask`). Done when a host test shows a page in a Web Browser Tab under the root and
   types into it.

19. **Floating windows under the root.** be-sdk-root's `floating.rs`:
    - Windows of a child's app (an editor placed in the session) are drawn in its own views, since
      the root asks children without windows; an `at-pointer` window opens at the pointer the main
      window saw last.
    - The springs that pull a moved window to the displays' edges and other windows (`Spring`), and
      a gesture held by the pointer that began it (the own UI's `Gesture::pointer`): any pointer's
      moves follow it.
    - A window carried over the desktop's bars is drawn above them and takes their presses; the bars
      belong above it, so a press on the Windows bar's chip reaches the shell.
    - A window opened over one being moved is kept in the work area each time the root asks its
      screens, so it lags while held over a bar.
    - `above` and `fullscreen` are tested in be-sdk-window-stack alone, not under the root.
    - The intercepts of a window's editor (`hosts-windows`) are not taken, as be-host takes them.
      Depends on the next item: an app reports its chords only from the view holding its
      keyboard (be-sdk-beui-platform's `requests`, `keyboard == Some(id)`), and a workspace placed
      in a session window never holds it under the root. With it, `Intercepting` takes a list of
      screens, the session's last, then each editor placed in one of the session app's windows
      (a layer whose `placer` is a window of the app's, `Embedded::floating_screens`), registers
      the union of their chords with the router, and hands a chord to the innermost one around
      the focus (following `placer` up from the focused layer) that asks for it.
    - A window opened (a session the desktop's Apps panel opens) takes no keyboard, where be-host
      gives it the keyboard: `be_root_in_place_of_the_hosts_ui_lists_the_desktops_window_keys_in_its_palette`
      presses into it first. Giving it the keyboard as be-root draws it (`Embedded` noting each
      window a commit opens with `WindowRequest::Open`, `Root::drew` focusing its layer, or the
      layer placed in it, once drawn, and handing the keyboard back to the layer that had it
      once the window closes) passes that test but breaks
      `a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions`: once the session's
      layer has heard `Focus(true)` as its window opened, a block made in it from the files' add
      picker focuses the new tab's content (the canvas) rather than leaving the files' `Name`
      field focused, as it is on dev. Find which app moves the focus there first.

20. **Program windows under the root.** be-host's desktop host (be-host-desktop, be-host-wayland)
    and `src/root.rs`:
    - Where the compositor thinks a composited window is (`place_windows`) is its layer's origin,
      upright and unscaled, so a window placed zoomed or turned opens its popups where it would be
      unzoomed and upright.
    - A drag a program starts (a Wayland data-device drag, a window's move) stays over the window
      it began on: `Catch` carries no `Over`.
    - A window's popups show only within its place, clipped by its layer; the pointer shape a
      program asks for is not shown.
    - Of what the core asks of its window (`host::finish`), `RootShell` hands on only `copied` and
      `close`: repaints, a paste, the pointer grab, full screen, file picks and unsent saves are
      dropped, and a pick's slot dropped leaves the app's pick unanswered
      (be-host-blocks' `serving/services.rs`).
    - A program window's tab sits at about (186,186) under the root
     (`be_root_lists_a_programs_window_on_the_desktop`) but sat at (154,154) under the own UI
     (`the_host_lists_a_programs_window_on_the_desktop`): not yet looked into. Find whether the
     root's placement is right on its own terms, not by matching the own UI, which step 16 deletes.
   - Add a test of a program window that minimized itself coming back from its chip.

21. **What `be3:root` lacks for text and the clipboard.** be-wasm-root-api, be-wasm-root-host,
    be-sdk-root, be-sdk-beui-root, be-host's `src/root.rs`:
    - Missing characters (an app's `MissingCharacters`, a `BeuiSurface`'s own) have no host call: a
      `host.fallbacks(characters)` answers from the system's fonts, as be-host-runtime's
      `Fallbacks` does.
    - A lazy clip (`ClipData::Lazy`) the root copies is never rendered: a `render-clip` export the
      host calls when a paste asks for it. An editor the root embeds offers unrendered pastes as
      nothing, since `be_host_runtime::render_clip` reaches only be-host's own apps.
    - Invite member offers no Share: a `host.share` call for the platform's share sheet.
    - Intercepted chords are the same in every window (`Embedding::intercept`); they become per
      window with step 23.
    - `drive paint` places the root's surfaces without their layer's opacity
      (`beui_root_painting::compose`).

22. **The lock under the root.** be-root, be-wasm-root-api, be-host's `src/root/platform.rs`:
    `frame-done` marks a frame locked, and the host shows nothing new after a resume or a lock
    request until one comes; the login session's "drawn twice" before a suspend counts such frames,
    not the root's frames since it was shown the lock. Lock is among the palette's rows while the
    host can lock, as in the own UI's palette.

23. **The root opens OS windows and offscreen windows.** The root has the host's one window today.
    `be3:root` gains window requests and reports (`WindowRequests`, `WindowReports`): the root opens
    a window per display, floats dock tabs out and lets popups escape their window, and opens
    offscreen windows the host composites into a texture. With them, a lock layer per window or
    display, each its size; a floating window kept within the work area of the display it is on,
    not the view it opened from; intercepted chords per window; and files dragged from outside
    named by the window they are over (beui's `Incoming::FileDrag`, `Program::file_drag` and
    be-host's `Taken::Files` name none, so the host hands the root every drag as its main
    window's). be3:root's frame names
    windows by id rather than the host's one window (`FrameRequest::window`). An offscreen
    window's texture is composited only when it has damage and handed back by handle on the
    host's device. Done when: a root test opens a second window, draws a layer list into it and
    closes it, natively; and one opens an offscreen window, draws an app's surface into it and
    reads the texture back. Depends on plans/beui_platforms_stand_alone.md, steps 1 to 6 (the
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

25. **The root's housekeeping.** be-root, be-sdk-root, be-host:
    - `HostCore::warm_apps` runs only under the own UI, so no app is compiled ahead of its first
      use: the root, or the host for it, warms the apps in use.
    - The root stops idle apps, as be-host-runtime's runtime stops an app with no editor open once
      unused for a while; the host enforces hard memory limits and reports memory pressure.
    - The host starts the root before its window, as it starts a restored workspace's apps
      (decisions/host_startup_overlaps_app_loading.md), so the root can spawn them meanwhile;
      until the window and the GPU exist, the root can only spawn and link apps.

26. **The editor as a grant.** Write the design note
    decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md has as "Under study": an
    editor's frames, rendering and input as a grant the root hands an app, its grants per editor
    rather than per instance, and whether claiming an app's direct calls from the frames the root
    forwards comes back with it. It would restore what grants per instance lost: a revision
    preview's editor in a granted instance makes published calls be-host's runtimes refuse it, and
    every editor in the shell's instance gets the shell's watches and calls (`platform_grant`'s
    shell flag). Done when: the decision records what was decided, and later steps are added here.

27. **Granting and revoking while an instance runs.**
    (decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Required"). The sandbox API
    grants and revokes an interface on a running instance; the root keeps each instance at the
    union of its open editors' grant sets (session editor, tab, preview, shell, headless), limited
    to what the person approved for the app; revoking ends the grant's watches and pending calls.
    An app open only as a preview then holds no published calls, and the shell's grants go once no
    shell editor is open. Done with tests in be-wasm-sandbox-host and be-sdk-root. Touches
    be-wasm-sandbox-api, be-wasm-sandbox-host, be-wasm-host, be-sdk-root, be-host-blocks'
    `platform_grant`.

28. **Apps the root embeds play sound.** An app of be-host's own plays audio
    (`shell-message.play-audio`, be-host-runtime's `audio.rs`); under the root the shell message is
    dropped (`Forwarded::shell`). The root relays an editor's PlayAudio to its host, as it relays a
    copy, and the host plays it with be-host-audio. Done when: a host test under the root plays a sound
    the host hears asked for. Touches be-sdk-root, be-wasm-root-api, be-host-blocks, be-host.

29. **Sound as PCM, decoded in guests.** Depends on step 28. `be3:capabilities` gains sound output
    as PCM streams, granted as the network is; decoding (rodio and symphonia in be-host-audio) moves
    into a guest library apps link, and the PlayAudio relay of step 28 goes. Natively over cpal, on
    the web over Web Audio from the worker. Done when: an app plays a sound through the capability in a
    test on Linux; be-host-audio keeps only output.

30. **Space as a guest, and the host's OpenXR part, with late latching.**
    Depends on plans/be3_gpu_is_wasi_webgpu.md, plans/beui_platforms_stand_alone.md and step 23.
    Space (`beui-layer-space`) moves into a guest of its own: while it is on, it is the root and
    drives the compositor, which, like every app, knows nothing of VR. The host's part is OpenXR
    (beui-layer-xr without its beui `Layer` wrapper) and compositing a composition layer's panel
    straight into its swapchain image (other panels are step 23's offscreen windows), with the latest poses latched into the root's GPU work. The detail is
    plans/space_in_a_guest.md.

31. **Strip the host.** In three parts.

   31a. **What beui be-host still links.** Depends on steps 16 and 30,
   plans/beui_platforms_stand_alone.md and plans/beui_platform_drm_split.md, which leave the
   platform adapters carrying no beui and Space in a guest. Dropping beui from be-host is not a
   goal of its own, and no work is done only for it: what beui be-host no longer uses after
   those plans goes from its dependencies, and what it still uses (its compositing pass, say)
   stays. A rule in buck/cargo/layers.bzl (guides/repository.md) keeps
   `beui-components-*` and beui's text and fonts out of be-host and the be-host-* crates, so no
   UI is built in the host again. Touches be-host and the be-host-* crates.

   31b. **The block stack leaves be-host.** Depends on steps 8 and 16. Delete be-host-stack's
   native thread, tokio runtime, rustls, tungstenite and ureq path, its browser path (`web.rs`,
   `be-worker.js`, `be_worker_run`, `host_files.rs`'s keeper, which the stack's own files
   replace), be-host-runtime's `Forwarded` and block serving with be-host's own apps, and
   `HostCore`'s core part. The CLIs (`be`, `be sync`) and be-server's tests keep be-block-client's
   native transport.

   31c. **The decisions and guides.** Depends on steps 31a and 31b. Rewrite
   decisions/beui_facade_excludes_the_engine.md (the app runtime uses beui-host's engine),
   decisions/app_tests_run_as_wasm_guests.md (the host's own crates paint natively) and
   decisions/beui_space_keeps_one_renderer_per_texture.md (the host composites Space's panels).
   Update guides/apps/runtime.md, guides/desktop.md, guides/running/web.md,
   guides/running/drive.md, guides/beui/space.md, guides/pan_and_zoom.md and
   guides/testing_a_gui.md.
