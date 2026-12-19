# beui: Document and Context reached through their concerns

Depends on: none.

`Document` and `Context` are already split into a struct per concern (projects/be3/guides/beui/core.md lists
them), but both still carry one-line forwards to those structs: `document.rs` has about 100 public
methods and `context.rs` about 80. What is left is the public surface.

## The rule

Judge the surface on API quality alone, however much churn it costs: nothing outside the
repository uses beui yet.

- A concern is reachable one way, never both. Callers reach it through the handle or accessor
  that owns it (`ctx.windows()`, `document.input()`, `document.preference_state()`, ...), and
  that struct has a small, well-named API.
- A forward stays on `Document` or `Context` only where it is the best name for an operation
  that is the type's own or common enough to deserve it, and the PR that keeps it says why.
- What only beui-core calls is crate-private.

There is no line-count target.

## Steps

1. **Context's clock, preferences and touchscreen as handles.** The clock (`now`, `stop_clock`,
   `run_clock`, `clock_stopped`, `set_clock`, `advance_clock`, `frame_time`), the preferences
   (`preferences`, `motion`, `preference_layers`, `preference_layer`, `set_preference_layer`)
   and the touchscreen (`touchscreen_attached`, `set_touchscreen_attached`) become handles like
   `ctx.windows()`, and every caller moves. Done when: those methods are gone from `Context`.
   Touches beui-core and every crate calling them (platforms, runner, layers, be-host, tests).
2. **Context's remaining forwards.** Go through `Context`'s public methods (`set_fullscreen`,
   `close_window`, `raise_window`, `request_window`, `set_cursor_icon`, pointer lock,
   `set_ime_area`, scale and zoom, repaint requests, ...). Each that belongs to a concern with a
   handle moves to it; each kept has a reason. Done when: `Context` is the frame loop (`run`,
   `run_with`, the paint recording helpers) plus the kept, justified forwards. Depends on:
   step 1.
3. **Document's input and window forwards.** Focus and key listening (`focus_ancestry`,
   `listen_keys`, the focus methods in other `impl Document` files), the window hosting reads
   (`window_hosts`, `key_window`, `window_origin`, `work_area`) and the `watch_*` signals move
   to `document.input()`, `document.actions()` or a windows accessor; callers migrate.
4. **Document's service and preference forwards.** The clipboard, share and file methods
   (`copy`, `share`, `request_paste`, `pick_file`, `save_file`), test ids, component records,
   preferences and colours (`preferences`, `motion`, `color_scheme`, `resolve_color`,
   `set_color_definitions`, `set_preference_layer`) are reached through their structs'
   accessors, or kept with a reason. Done when: every public method left in `document.rs` and its
   `impl Document` files is the tree, layout, paint, damage, or a justified forward.
5. **Guide.** `projects/be3/guides/beui/core.md`'s description of the split says concerns are reached
   through their handles and accessors, not through `Document`'s and `Context`'s methods.
   Depends on: steps 2 and 4.
