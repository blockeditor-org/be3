# beui: Document reached through its concerns

Depends on: none.

`Document` and `Context` are already split into a struct per concern (projects/be3/guides/beui/core.md lists
them), and `Context`'s are reached through its handles, but `Document` still carries one-line
forwards to its structs: `document.rs` has about 100 public methods. What is left is its public
surface.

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

1. **Document's input and window forwards.** Focus and key listening (`focus_ancestry`,
   `listen_keys`, the focus methods in other `impl Document` files), the window hosting reads
   (`window_hosts`, `key_window`, `window_origin`, `work_area`) and the `watch_*` signals move
   to `document.input()`, `document.actions()` or a windows accessor; callers migrate.
2. **Document's service and preference forwards.** The clipboard, share and file methods
   (`copy`, `share`, `request_paste`, `pick_file`, `save_file`), test ids, component records,
   preferences and colours (`preferences`, `motion`, `color_scheme`, `resolve_color`,
   `set_color_definitions`, `set_preference_layer`) are reached through their structs'
   accessors, or kept with a reason. Done when: every public method left in `document.rs` and its
   `impl Document` files is the tree, layout, paint, damage, or a justified forward.
3. **Guide.** `projects/be3/guides/beui/core.md`'s description of the split says concerns are reached
   through their handles and accessors, not through `Document`'s and `Context`'s methods.
   Depends on: step 2.
