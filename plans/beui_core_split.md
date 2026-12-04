# beui: a smaller beui-core

Depends on: none.

`beui-core` is about 34k lines. `Document` (`document.rs`, 3240 lines, about 100 fields, `impl
Document` blocks in 26 files) bundles the tree and layout with timers, clipboard and file queues,
actions, test ids, inspector requests, theme and preferences, focus and the software keyboard.
`Context` (`context.rs`, 2233 lines, about 90 fields) bundles the frame loop with windows,
accessibility publishing, drive queries and mouse, touch and keyboard simulation. The tree stays
reactive (decisions/beui_native_tree_is_reactive.md); this is about size and what belongs where.

## Done means

- `Document` keeps the arena, the root, layout, paint, damage and `Element`; services (timers,
  clipboard, paste, share, files, actions, test ids, component records), preferences (theme,
  motion, colours) and input state (focus, keyboard, modifiers) are their own structs.
  `Context` is the frame loop; windows, platform services and simulation are their own. Neither
  file is over about 1000 lines.
- Development tools leave the core for the `beui-devtools` crate, which the core reaches only
  through hooks: the paint verifier (`paint/verify.rs`) and the inspector's change and damage
  flashes (`flash.rs`). The accessibility dump (`program/accessibility_dump.rs`) stays (step
  13). What stays besides: `drawn_cursor.rs` and
  `touch_cursor.rs` draw the cursor icons the DRM and web platforms show; `fade.rs` is
  ordinary drawing; `ScreenSimulation` is state `Context` holds, set by the inspector; the
  software keyboard host is already a trait.
- beui-view holds bindings only. `KeepAlive` is beui-tree's already (`beui_tree::keep`);
  beui-view keeps only its tree's `Kept`, as plans/beui_tree.md has each tree do. The action
  registry (`actions.rs`) is unstyled's, reaching the document through beui-view's
  `ActionsHost` (step 15).
- The windowing maths of virtual lists is shared where it is maths: both cores estimate, place
  and find rows with `beui_types::rows`. The walk stays each core's: natively rows are measured
  as they are laid out (`beui-core/src/base/virtual_list.rs`), while on HTML a range is built
  and the browser measures it (`beui-view/src/html/virtual_list.rs`).
- `rich.rs` (line breaking over shaped runs) is its own crate, `beui-text-layout`, independent
  of `Document` (step 20).
- `Document`'s and `Context`'s public surface is judged on API quality alone, ignoring churn,
  since nothing outside the repository uses beui yet: a one-line forward goes where callers are
  better off reaching the concern itself (a public accessor, such as `document.input()`,
  returning the concern's struct with a small, well-named API), and stays where it is the best
  name for a common operation; a concern is reachable one way, never both; what only beui-core
  calls is crate-private.
- `guides/beui/core.md` describes the split.

## Steps

1. Done: what a document asks of the platform (`Requests`) and its test ids (`NodeTestIds`) are
   their own structs, crate-private fields of `Document` behind its methods.
2. Done: its timers are `FrameTimers` (`timer.rs`).
3. Done: its actions (the hooks that run requested actions, the published groups, which window
   hosts which) are `DocumentActions` (`actions.rs`).
4. Done: its preferences (theme, motion, canvas touch, colour definitions) are
   `DocumentPreferences` (`preferences.rs`).
5. Done: its input state (focus, keyboard and input method, modifiers, the last pointer) is
   `DocumentInput` (`document_input.rs`); outside code reads it through `Document`'s methods.
6. Done: the component records and states left on its nodes are `NodeComponents`
   (`component_records.rs`).
7. Done: `Context`'s input and screen simulation are `SimulationState` (`simulation.rs`),
   reached through `ctx.simulation()`.
8. Done: `Context`'s clipboard, share sheet, paste and file dialog services are
   `RequestsState` (`platform_requests.rs`), reached through `ctx.requests()`.
9. Done: `Context`'s windows (the main one's state and requests, the others it knows and shows,
   layer spaces, escaped layers, window requests) are `WindowsState` (`context_windows.rs`), reached through
   `ctx.windows()`.
10. Done: `Context`'s drive queries and holds are `DriveState` (`context_drive.rs`), its actions
    `ActionsState` (`context_actions.rs`); its accessibility fragments, actions and kept dump are
    `AccessibilityState` (`context_accessibility.rs`); each is reached through its handle
    (`ctx.drive()`, `ctx.actions()`, `ctx.accessibility()`).
11. Done: what `Context` does with its windows' state (each window's requests, reports, the
    known windows, the shown ones, escaped layers' targets and dismissals) is `WindowsState`'s
    methods, reached through the `Windows` handle.
12. Done: the paint verifier and the change and damage flashes are `beui-devtools`'
    `PaintVerifier` and `Flashes`, reached through `beui_core::paint_tools`' hooks
    (`install_paint_tools`, `Document::set_paint_flashes`).
13. Declined for now: the accessibility dump stays in the core and in `FrameOutput`. It is not
    a test tool: drive (beui-layer-drive) and the headless platform find and click test ids
    through it, so product builds compute it anyway, and carrying it in `FrameOutput` keeps it
    consistent with the frame that painted it; a separate query could read a tree a frame
    older or newer. Moving it would edit about 158 call sites in 10 to 15 crates for a
    thinner `FrameOutput`.
14. Done: `KeepAlive` was beui-tree's already, and the virtual lists' maths is shared in
    `beui_types::rows`; each core keeps its own walk.
15. Done: `ActionsHost`, a supertrait of `Backend` in beui-view's `contract.rs`, gives the action
    registry what it asks of a document (`beui_view::actions_host`); `actions.rs` is
    beui-components-unstyled's, re-exported by styled, so apps reach it as `beui::styled::…`.
    `Context`'s actions are `ActionsState` (`context_actions.rs`, `ctx.actions()`) and
    `Document`'s `DocumentActions` (`Document::actions()`).
16. Done: the document's measurement cache is `Measurements` (`measurements.rs`), its
    placements `Placements` (`placements.rs`), and what layout never culls `Culling`
    (`culling.rs`).
17. Done: subtree removal is `document/arena.rs` and the core's half of the paint check
    `document/paint_check.rs`, child modules of `document` holding the same `impl Document`.
18. Done: `show_content` is its phases in `document/frame.rs` (following the viewport, taking
    input, laying out, placing what layout hands on, painting, publishing), with `paint` and
    `settle_moves`; the layout loop is `document/layout_loop.rs`. `document.rs` is about 1800
    lines, most of them the one-line methods through which the structs above are reached.
19. Done: `Context`'s paint recording is `PaintRecorder` (`paint_recorder.rs`); its output
    types (`FrameOutput`, `WindowOutput`, `Moved`, `EscapedOutput`) are `beui_core::frame_output`;
    its scale (the platform's pixels per point, zoom, what applies) is `Scale` (`scale.rs`); its
    display pacing is `PacingState` (`pacing.rs`), a driver's holds `DriveState`.
20. Done: `rich.rs` and the shaped text it lays out (`Galley`, `GalleyLine`, `Glyph`, `Wraps`) are
    the `beui-text-layout` crate; the core shapes (`FontBackend`) and paints them
    (`Painter::rich_runs`).

## Where the work stopped

Paused after step 15. Every `Context` concern split so far is a handle borrowing it (`windows()`,
`requests()`, `accessibility()`, `simulation()`, `pacing()`, `drive()`, `actions()`,
`software_keyboard()`), and `Document`'s are accessors returning their structs (`input()`,
`performance()`, `actions()`, `preference_state()`). `document.rs` is about 1800 lines and
`context.rs` about 1300, so "Done means"'s 1000 lines is not met yet. Next:

- `Context`: the clock (`now`, `stop_clock`, `run_clock`, `set_clock`, `advance_clock`,
  `frame_time`) and the preferences and touchscreen methods are concerns that could be handles
  like the rest; the frame loop (`run`, `run_with`, `begin_frame`, `end_frame`) and the paint
  recording helpers (`draw_into`, `set_aside`, `put_back`, `report_damage`) are what stays.
- `Document`: about 100 public methods, most one-line forwards to the structs above. Judge each
  by the rule in "Done means": keep a forward only where it is the best name for a common
  operation, and otherwise have callers reach the concern's accessor. Focus and key listening
  (`focus_ancestry`, `listen_keys`) and the window hosting reads (`window_hosts`, `key_window`)
  are the clearest candidates.
