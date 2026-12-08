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
  Android still runs the own UI (step 7).
- The block stack still runs in be-host under the root: be-host's `HostCore` serves the root its
  core and its editors through `be3:root` (`Reach::Host` in be-sdk-root's `stack.rs`;
  decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md). The stack's
  instance (`crates/be-host-stack-instance`, `be3:stack`) answers everything the root needs, and
  be-sdk-root-testing's root runs it (`Reach::Instance`), but no host lets be-root spawn it yet
  (steps 1 to 8).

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

Until the switch (steps 4 and 6) it also keeps `HostCore`'s block stack, `Forwarded`,
`src/root/block_stack.rs` and `src/root/serving.rs`; step 31b removes what is left of them.

The host has no text and no fallback UI of its own. A window opens at once and shows a plain
background colour until the root commits its first frame. Where be-host already owns what the
screen shows before then, it keeps that instead: on Android the splash screen, held with
`setKeepOnScreenCondition` (step 7); in the login session what the display showed; on the web DOM
text while the root loads. A failure before the first frame is logged and the window stays blank.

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
and pan-drag first), whether it captures presses (a scrim, a popup), whether a press focuses it,
and its placer. The router's rules are be-lib-input-router's (its crate docs): one hit test
against the last committed list, gesture claims outermost first (guides/pan_and_zoom.md,
Gestures), a press holding the pointer until every button lifts, keys to the focus but the chords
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
are granted only the network, timers and files (`NO_GRANTS_YET`).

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

- **The clock:** the host owns the frame clock and hands it to every guest. drive's stopped and
  hurried clock, its pinned wall clock and `STOPPED_CLOCK_FRAME_BUDGET` apply to all guests alike,
  granted instances' timers included (step 2). With a headset, the clock is `xrWaitFrame`'s
  predicted display time.
- **Sound** is PCM output from the host, decoded in guests (steps 28 and 29); hardware video
  decoding into textures, if it comes, stays in the host.
- **Memory:** the root decides which idle apps to stop; the host enforces hard limits and reports
  memory pressure (step 25).
- **The HTML core:** on the web the root and shell still draw to canvases. Moving them onto
  beui's HTML core (VISION.md) is left to a later plan.

## Steps

Each step lands on its own.

1. **Delete the accounts hand-over.** No data is migrated, so be-host's accounts are never handed
   to the stack's instance. Delete `HandOver`, `hand_over_accounts` and `remove_logs` where
   be-host-base defines them, in `src/host_state/accounts.rs`, with the doc comments there that
   promise the hand-over, their re-export in `src/host_state.rs`, and their tests in
   `host_state/tests`
   (`a_hand_over_a_crash_cut_short_is_finished`, `a_stack_directory_holding_accounts_keeps_them`,
   `the_accounts_move_into_the_stacks_directory_with_what_their_log_held`). Touches be-host-base.

2. **Granted instances' timers on the frame clock.** `be3:capabilities`' `timers.sleep-until`
   fires on the monotonic clock (be-wasm-host's `capabilities.rs`), so drive's stopped and hurried
   clock do not reach a granted instance, and the host tests under the switch would race real time.
   Done when: the host hands the sandbox its frame clock, a sleep fires when the frame clock reaches it,
   and a test with be-wasm-capabilities-testing sleeps on a stopped clock that only advancing it
   wakes. On the web the shim's `setTimeout` follows the page's frame clock alike, best-effort.
   Touches be-wasm-host, be-wasm-sandbox-host, be-wasm-capabilities-shim.

3. **be-host grants its root the network, files and type modules.** `src/root/window.rs` gives the
   root's `Capabilities` only `platform`. Done when: natively it also gives `net` (be-block-client's
   `net::Native`), `files` (a directory under the data directory, the stack's own) and
   `type_modules` (the staged apps' type modules), and a host test has be-sdk-root-testing's root
   spawn the stack's instance in be-host and add a local account through it. Touches be-host's
   `src/root/window.rs`.

4. **The switch, natively.** In two parts: 4a lands what the switch needs piece by piece, 4b
   switches at once.

   4a. **What the switch needs, before it.** Depends on step 3. Each of these lands on its own,
   served by the stack's instance and by the root on `Reach::Host` alike, and tested with
   be-sdk-root-testing's root spawning the instance in be-host as step 3's test does; one that
   cannot be served on `Reach::Host` moves to 4b.
   - drive's `synced`, `offline` and `busy` (the stack's reasons and its transfers under way,
     `Transfers::busy`) reach the instance through a `be3:root` export the root answers.
   - The root tells the host whether the session's editor shows, which says whether the desktop's
     programs own their windows' input (`desktop_host::configure`'s `owned`, read today from the
     host's `StackState::showing`).
   - Switching organization and the discard it asks about move from `host-command` and
     `host-view.discarding` to the stack's `core-command` and `core-view`, since the instance knows
     the changes unsaved. Close goes through the root: the host asks the root before it closes (its
     window's close, a login session's log out), and the root reads the instance's `saving` and asks
     the person to discard, as be-host asks today (`close_requested`); `core-failure.unsaved` counts
     the instance's changes.
   - An editor closing: the instance tells the root on a `be3:stack` watch, `closing(seen)`. The
     session's editor closing itself closes as the root's own Close does (or logs out in a login
     session); the shell or a placer closing another's editor (`may_close`) names it, and the root
     lets go of the place showing it.
   - The host's writes of the settings it applies (keeping or reverting displays, the theme) go to
     the root's `settings-writes`, which relays them to the instance.
   - The instance tells the root of an editor that broke the app protocol, and the root stops its
     app, as be-host does today.
   - The root checks that the instance a service call names runs the app it says (be-host's
     `root::file_dialogs` takes only the app from it today).

   Touches be-root, be-sdk-root, be-host-stack, be-host-core, be-wasm-root-api, be-wasm-stack-api,
   be-host's `src/root*`.

   4b. **The switch.** Depends on steps 1, 2 and 4a. be-root spawns the stack's instance at start
   when its host can grant it (natively), calls `reach_instance`, and again for an instance
   spawned in place of one that stopped; on a host that cannot (the web until step 6) it stays on
   `Reach::Host`. be-host natively under the root runs a host of the platform's parts alone (its
   state and the host-applied settings, displays, the lock and power, input devices, the desktop's
   services, the login session, statistics, the clipboard, `open-page`): no `StackState`,
   `AccountStore`, block stack, `Forwarded`, `root/block_stack.rs` or `root/serving.rs` serving,
   `Hosts` or transfers. be-host's own UI keeps `HostCore` until step 16. Add the end-to-end host
   tests the instance had none of: a transfer an editor asks for (moving a block in the files
   pane), and an editor picking a file through the root (`be3:stack`'s `services`).

   Done when: the host tests under the root pass, the instance's data in its own directory;
   guides/apps/runtime.md and guides/blocks/workspaces.md say where the accounts live. Touches
   be-host (`src/root*`, `main.rs`), be-root, be-sdk-root, be-host-stack, be-host-core.

5. **The stack's instance on the web.** Depends on step 4. `?root=` spawns the instance in a
   worker with its grants: the network, timers and files on OPFS already work (guides/running/web.md),
   and the web sandbox grants type modules too (it refuses every grant but those three today,
   `NO_GRANTS_YET`). The instance's directory is its own in the origin's storage; the host's
   worker keeps no accounts for it. Done when: a web host test script has be-sdk-root-testing's root
   spawn it and add a local account. Touches be-wasm-sandbox-host's `web.rs`, be-host's
   `src/root/page.rs`.

6. **The switch on the web.** Depends on step 5. be-root reaches the instance on the page as
   natively, and be-host's page under the root runs no stack of its own (`be-worker.js`'s stack
   serves only `?root=none`). On the web a page opens only within a press, so the root drops the
   stack's sign-in pages there and the person presses Open browser. The root relays the host's
   push subscription and the pushes it receives to the instance's `push-key`, `register-push`,
   `unregister-push` and `open-push`, and hands the notification each answers to the host. Done when:
   the root's web host test scripts pass. Touches be-host (`src/root/page.rs`, `main.rs`), be-root.

7. **Android runs the root.** be-host's `android_main` (`src/main.rs`) runs the own UI's `Shell`,
   and `android-assets` in `crates/be-host/BUCK` stages no roots. Done when: `android_main` runs
   `RootShell` with be-root, `android-assets` stages `roots`, `MainActivity` keeps the splash
   screen until the root's first frame (`setKeepOnScreenCondition`), and
   `./scripts/buck build //crates/be-host:android` builds. Compile-checked and reviewed, not tested
   on a device. Android gets the root's grants as the other native hosts do (step 3), so after
   step 4 it reaches the stack's instance too. Touches be-host (`main.rs`, `BUCK`,
   `android/java`).

8. **Remove `Reach::Host` and the `be3:root` twins.** Depends on steps 4, 6 and 7. be-root holds
   the `Stack` directly: `Reach`, `reach()` and `reach_through`'s `Host` go, and `be3:root` loses
   `saving`, `ask-core`, `make-secret`, the editor calls, the block reads (`block-types`,
   `find-blocks`, `block-names`, `open-block`, `thumbnail`, `keep-thumbnail`), `host-view.stack`,
   `host-view.hosting` and `host-command.stop-hosting`, and `settings-blocks` with `be3:stack`'s
   `hold-settings` (the instance names its layer blocks itself, holding the sessions and profiles
   since `RootSettings` moved into it), which be-wasm-root-host stops serving. Rewrite
   decisions/a_roots_embedded_editors_are_served_by_its_host_until_step_5.md as the stack's
   instance serving them. Touches be-sdk-root, be-root, be-wasm-root-api, be-wasm-root-host,
   be-wasm-stack-api, be-host.

9. **Smaller updates.** Depends on step 4. Within the instance the reader reads the worker's
   `Seen` on its own thread, so the postcard handover and its diff (`seen::publish`, `Handover`)
   go for the guest; only native be-host's own stack keeps them until step 31b. Across to the root,
   `core-view` is built only when the stack or an area changed and is split into a watch per area,
   as `saving` is, so a keystroke sends no account or session. The same holds for everything that
   crosses between the root and the instance, editors' frames included, not only `core-view`: an
   update sends whole what is not a persistent map, and a map's changed entry whole (an open
   block's `Content` on each of its edits, the outbox and the owing lists on each change, an
   editor's queued frames), so send content as its edit (the block's own operations or a byte
   delta), or keep a value's `Arc` identity across updates so one not replaced is never sent
   again. Done when: the bytes crossing per
   keystroke in a large text block are measured and do not grow with the block. Touches
   be-host-stack, be-host-core, be-wasm-stack-api, be-sdk-root, be-root.

10. **Without a UI.** Depends on steps 4 and 7. An entry of the root that spawns only the stack
    and starts no surface, for Android's push (`device_push::receiving`, its RFC 8291 decryption
    moving into the stack) and background sync, run on Linux headless in a test; its memory is
    measured and recorded here. With it an editor of the instance turns this device's pushes on or
    off (`be3:account`'s push switch, be-host-blocks' `serving/services.rs` calling
    `push_device::set`): the instance installs no `push_device::Handler`, so it answers that this
    device cannot show notifications; the switch goes to the root and its host, which installs the
    handler (the web's and Android's), as the platform services do. Android's receiver is
    compile-checked only.

11. **A GPU device lost under the root.** `RootShell::renderer_replaced` stops the root, whose
    children drew on the lost device, so a lost device ends be-host natively, the whole login
    session included, where the own UI moves to the new device (`be_host_runtime::replace_gpu`).
    Done when: the root and its instances restart on the new device (or move to it), and a test on Linux
    destroys the device (as be-wasm-gpu-host's tests do) and sees the session go on. Touches
    be-host's `src/root.rs`, be-wasm-root-host, be-wasm-sandbox-host.

12. **Own-UI host tests to the root: the canvas and its children.** Each still runs
    `Options::own_ui`; fix each gap at its source in be-sdk-root (`children.rs`, `camera.rs`,
    `handoff.rs`) and move the test to the root:
    - A drag that starts outside an inner canvas that took the frame does not give the frame back
      (a click does): `a_canvas_in_a_canvas_keeps_to_its_card_and_closes_when_pressed_outside`.
    - The game, entered again by a click after Escape, does not take the frame back, or a click
      away does not hand the canvas its bars back:
      `a_game_on_a_canvas_takes_its_first_drag_as_a_move_and_hands_its_bars_back`. The canvas's
      selection bar also shows under a pan-and-zoom editor that took its frame, which be-host hides.
    - A zoomed-out checklist's context menu is full size but stays within its card:
      `a_menu_from_a_zoomed_out_checklist_on_a_canvas_escapes_its_card_at_full_size`.
    - Adding a block from the picker's location page: the card is not yet at the menu's size in
      the frame that goes back:
      `going_back_from_the_add_pickers_location_page_draws_the_menu_and_its_card_in_the_same_frame`.
    - A popup a joined demo tab places does not open:
      `a_popup_a_joined_demo_tab_places_over_its_own_window_opens_over_that_tab`.

13. **Own-UI host tests to the root: the desktop's windows.** Fix in be-sdk-root's `floating.rs`
    and `children.rs`:
    - Super+drag on a window's content does not move it:
      `a_desktop_window_moves_by_super_drag_and_keeps_its_bar_on_the_screen`.
    - A docked tab dragged out to a window never shows as one, a frame waiting on the stopped clock:
      `a_window_over_a_tab_docked_on_the_desktop_draws_above_it`.
    - A session's tab's editors menu lacks the canvas's own actions:
      `a_session_in_the_desktop_gives_each_tab_only_its_own_blocks_actions`.

14. **Own-UI host tests to the root: the rest.** Some may need step 4 first.
    - `keep_hosting_outlives_the_editor_until_stop` and the hunt counterpart's hosting laptop
      (`be_root_in_place_of_the_hosts_ui_lets_a_player_dig_through_the_editor_that_hosts_the_hunt`):
      under the root be-host drops an editor's block commands (Keep hosting, Share, Export,
      `instance_heard`); the stack's instance acts on them itself (`StackEditors`), so these may pass
      after step 4. The workspace's dock also names no panes there, so the guest's files are
      cropped by `#workspace.files`.
    - `players_carry_on_with_the_next_host_once_the_first_closes_the_world` needs
      `reach_policies` under the root, then times out further on.
    - `the_storage_page_says_what_the_server_counts` and
      `a_new_image_asks_for_its_file_in_the_image_editors_own_dialog` time out.
    - `a_text_shown_while_its_app_is_slow_takes_the_caret_once_it_catches_up`: the keyboard
      Ctrl+Shift+Tab hands a view before the held app opened a window for it stays on the
      workspace's pane once the app catches up, where be-host passes it on as the window opens.
    - `be_host_stops_an_app_that_describes_a_tree_that_is_not_one`: the root stops an app whose
      tree update AccessKit would reject, as be-host-runtime's `set_frame_reports` does.
    The own UI's twins of root tests (`..._in_the_hosts_own_ui`,
    `the_add_menu_takes_the_pointer_over_the_splitter_beneath_it_under_the_hosts_own_ui`) go with
    step 16 rather than moving.

15. **The web on the root alone.** Depends on step 6.
    - `:web-dist` stages be-root, and `web_host_test` signs in under the root rather than on the
      own UI, so nothing on the web needs `?root=none`.
    - The web's note that a local account lives only in this browser (be-host's
      `ui/onboarding.rs`) shows in be-root's onboarding.
    - The page steps the root again within a host frame, as natively (`ROOT_PASSES`): from the
      answer's callback while the page's frame has time left.
    - The root's canvases follow the host's present, not the root's frames; be-host's `busy` on
      the page counts an app's step in flight (natively `Server::unsettled` does), so a settle
      under a root does not answer before an app reacts and scripts need not settle before each
      press.
    Touches be-host (`BUCK`, `src/root/page.rs`, `web-test/`), be-root, be-wasm-root-host's
    `web.rs`.

16. **Delete be-host's own UI.** Depends on steps 7, 12, 13, 14 and 15. Delete `src/ui`,
    `src/compositor`, `--own-ui` and `?root=none`, `Options::own_ui` and
    `HostTest::own_ui_device`, the own UI's twin tests and src/ui's component tests (`ui/tests`,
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

17. **Children under the root.** In three parts, each an agent session of its own.

   17a. **Placing children, and input to them.** be-sdk-root's `children.rs`:
   - A block's revision error (`be_host_stack::revisions::error`) reaches its placer's status only
     when the root shows its children again, not as the revision changes.
   - An editor's keyboard ask is acted on even while a popover or keyboard-taking layer of the
     editor's is open, since they are inside its screen and the root sees none.
   - A layer's rotation is not in its accessibility graft's placing, which only translates and
     scales; the hole a turned child takes presses from is its place's upright bounds; an occluder
     over a child placed above its placer hides it from presses but not from sight.
   - The children the root places get no backdrop of their own (be-host fills each child's laid box
     with its backdrop); only the session's view does.
   - Quick open's text opened at a hit shows no selection, though its editor is told where
     (`editor-event.reveal`).
   - Tab between surfaces: under the root, Tab in a surface of the root's own (its menu, a host
     panel) wraps within that document; handing it on at a document's ends needs beui to say when
     Tab would wrap.
   - An accessibility action's data is handed on as it came, so what it names in the tree's terms
     is not mapped to the node's own (`SetTextSelection`'s node ids, `ScrollToPoint`,
     `SetScrollOffset`).

   17b. **Dialogs, drops, cameras and docks.** be-sdk-root's `children.rs` and `embedded.rs`,
   be-host-blocks' `forwarded.rs`:
   - Creation dialogs: their height (be-host's `CREATION_DIALOG_HEIGHT`, `view_size`) and an
     Export dialog's are not in the child's status; dismissing one (`dismiss-child`,
     `dismiss_creations`) is not relayed; no test makes a block through one (an image's import).
     A dialog no app runs is worded as a block's.
   - Files dropped from outside: a `FileDrag` names no window, so a drop on a window other than the
     main one does not land; the files are read whole on the frame's thread and copied through the
     root's memory with no cap; a drop on a tab's body is placed by the main view's scale (be-sdk's
     `editor_state`), as a block dragged there is.
   - A placed child's `keep-fitted` and `fit` reach no camera (`Camera::hear_placed`); a presenting
     editor's own menus and popovers are never drawn.
   - An editor first laid out undocked and later moved into a dock tab's body keeps its undocked
     frame (be-sdk-beui's `DockedTabs::key`), under the own UI too; a dock whose host withdraws it
     for good keeps its tabs' windows until its editor goes.

   17c. **The apps the children share, and their tests.** be-sdk-root's `children.rs` (`Pool`)
   and be-root's `guest/session.rs`:
   - The app showing the session's block (`Embedded::spawn_block`) is not the pool's, so its
     children of the same staged app run in another instance of it.
   - The editors' lifetimes (one of two places going, the last going, an app failing) have no test
     with a fake app, which be-sdk-root has none of yet; its children tests drive `reconcile`
     alone.
   - A pick through a child's menu that its placer shows (`child-menu-pick`,
     `Children::pick_child_menu`) has no test under the root, and no editor found shows one: a pan
     and zoom editor, a text and a checklist on a canvas each leave the canvas's tab menu as it was
     when they take the keyboard.

18. **Anchored views under the root.** be-sdk-root's `lib.rs` and be-sdk-app-host's `anchored.rs`:
    `blocks-owner` (a modal anchored view keeping input from its owner) is not honoured; a view that
    leaves its bounds is not moved back into them (the own UI's `AnchoredScreen` shift). Add tests of
    a submenu, a zoomed or nested child anchoring a view, an editor closed while its view is open,
    and a raster other than 1.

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
    - A window opened (a session the desktop's Apps panel opens) takes no keyboard, where be-host
      gives it the keyboard: `be_root_in_place_of_the_hosts_ui_lists_the_desktops_window_keys_in_its_palette`
      presses into it first.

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
      (`src/root/painting.rs`).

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
    not the view it opened from; and intercepted chords per window. be3:root's frame names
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
    - Block Stack State shows `PANEL_NOT_DRAWN`: after step 4 its lines come from the instance.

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
