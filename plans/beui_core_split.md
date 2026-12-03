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
- Development tools leave the core for a `beui-devtools` crate (or beui-inspector): screen, touch
  and cursor simulation (`screen_simulation.rs`, `touch_cursor.rs`, `drawn_cursor.rs`), the
  software keyboard host, `program/accessibility_dump.rs`, `paint/verify.rs`, damage flashes
  (`flash.rs`, `fade.rs`) and inspector requests. About 2k lines.
- beui-view holds bindings only: `actions.rs` (994 lines) moves to unstyled, `KeepAlive` to
  beui-tree (plans/beui_tree.md).
- The windowing maths of virtual lists, in `beui-core/src/base/virtual_list.rs`,
  `beui-view/src/native/virtual_list.rs` and `beui-view/src/html/virtual_list.rs`, is one pure
  function (range, anchor, overscan).
- `rich.rs` (line breaking over shaped runs) is its own crate, independent of `Document`; the
  canonical rich layout API it gives settles the deferred item in `plans/deferred/html_core.md`.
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
7. Done: `Context`'s input and screen simulation are `Simulation` (`simulation.rs`).
8. Done: `Context`'s clipboard, share sheet, paste and file dialog services are
   `ContextRequests` (`platform_requests.rs`).
9. Done: `Context`'s windows (the main one's state and requests, the others it knows and shows,
   layer spaces, escaped layers, window requests) are `ContextWindows` (`context_windows.rs`).
10. Done: `Context`'s drive queries and actions are `DriveQueries` (`context_drive.rs`); its
    accessibility fragments, actions and kept dump are `ContextAccessibility`
    (`context_accessibility.rs`).
11. Done: what `Context` does with its windows' state (each window's requests, reports, the
    known windows, the shown ones, escaped layers' targets and dismissals) is `ContextWindows`'
    methods.
