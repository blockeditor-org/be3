# Declarative dragging across apps

Depends on: none at the plan level; see each step.

Every drag in beui that moves an item is a description of where it can end up: drop sites give
candidates, and unstyled's board does the rest (choosing, the floating item, snapping, the
preview, keyboard moves, Escape, edge scrolling and showing the drag to peers). That is built
within an app (projects/be3/decisions/beui_drags_are_reachable_places.md, projects/be3/guides/beui/components.md; the
spec language is beui-types' `drag/spec.rs`), and across apps for blocks and files, which the root
carries as a clip from one app's board to another's (projects/be3/guides/apps/host_services.md,
projects/be3/decisions/a_drag_between_apps_is_a_clip_its_target_places.md). What is left is an
editor's own items.

## Steps

1. **Between blocks.** An item dragged into another block of a type that takes it (canvas to
   canvas, list to list) moves on a plain drop and copies with a modifier; without write access
   to the source it copies. The item leaves as the clip a copy of it puts on the clipboard, and
   lands as a paste of it does. The source holds a tentative removal
   (projects/be3/decisions/tentative_edits_wait_for_release.md); on drop the target writes the
   insert first and the source then commits its removal, so a crash between the two leaves a
   copy, never nothing (projects/be3/decisions/beui_a_move_between_drop_sites_is_the_apps.md).
   `editor-event.drag-ended` says nothing of how the drag ended today: for this it says
   whether the item was moved. A canvas ends its move gesture today when its carry is over none
   of its places: it should show the items at home instead, and end the gesture with the carry.
   Done when: a host test moves a shape from one canvas to another and copies one with the
   modifier. Crates: be-sdk-api, be-sdk, be-sdk-beui, be-sdk-root, be-app-infinite-canvas.

## Not decided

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
