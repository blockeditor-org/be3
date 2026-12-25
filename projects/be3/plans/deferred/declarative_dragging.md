# Declarative dragging: what is not decided

Depends on: none.

Every drag in beui that moves an item describes where it can end up, within an app
(projects/be3/decisions/beui_drags_are_reachable_places.md, projects/be3/guides/beui/components.md)
and between apps (projects/be3/decisions/a_drag_between_apps_is_a_clip_its_target_places.md).
Decide each when a site needs it:

- **A site that comes or changes mid-carry.** Specs, and what decides them, are read at the
  lift, so a site mounted mid-carry gains no places until the next one, and a site whose content
  changes underneath (a peer removes a pane) keeps its old candidates.
- **Rows a `VirtualList` has not built** have no rects. Either `slots_in` uses its estimates, or
  containers answer "where would a child of this size go between each pair" themselves; a
  wrapping grid needs the latter.
- **Size in a different container.** An item carried into a narrower list keeps its home size
  until it lands; accept a one-frame correction unless it shows.
- **Moving a row between lists without rebuilding it**, as a `Kept` under one `KeepAlive`
  around both (projects/be3/guides/beui/core.md): when a caller rebuilding rows is too slow.
- **`Between`** (blending between discrete states): only if a drag needs it.
