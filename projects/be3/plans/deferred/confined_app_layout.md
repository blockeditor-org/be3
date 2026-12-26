# Confined apps: a layout service that wraps an app

Depends on: projects/be3/plans/a_shared_layout_tree.md, and projects/be3/plans/a_smaller_app_protocol.md step 5
(grants as interfaces a manifest names).

Deferred: plugins are trusted for now (projects/be3/decisions/plugins_are_trusted_for_now.md), so every app
may show anything outside its rectangle, and no grant says so: one every app held would check
nothing. This plan adds that grant, and is the design for an app that does not hold it.

## The design

The window manager serves the layout interface over an area. Today one instance does, the root
guest's, over the displays. An app without the grant to show anything outside its rectangle is
spawned under an instance of its own, a guest serving the app's placed rectangle, which spawns
the app with the app's grants and serves it:

- its tree: tabs, splits, bars and floating panes, inside the rectangle;
- its windows, as floating panes inside the rectangle;
- its anchored views (context menus, popups), drawn inside the rectangle;
- its fullscreen requests, filling the rectangle.

So a confined app can still rely on the whole protocol being there, and no GUI library has to
carry a docking system of its own. Its escapes are confined because what serves them holds no
grant to draw outside the rectangle itself, not because an outer layer clips them correctly: a
confined app is contained by construction. Any other part of the app protocol that sometimes
needs emulating goes in this same guest, so an app is wrapped at most once.

The root's window manager and the wrapping instance are the same implementation, beui's dock
(`beui-dock`, `beui-dock-state`) driven by the tree an app publishes, so they cannot drift apart.

The host refuses an unconfined escape (the screen an app without the grant opens for an anchored
view, its window requests), as projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md has
a spawner hand only what it holds. `AnchorSpace.bounds` (be-sdk-api), where a view's anchored
views may go, then is the wrapper's rectangle for everything inside it.

## Steps

1. The layout service as a guest of its own, on the dock the root uses, serving one rectangle:
   the tree, windows as floating panes, anchored views and fullscreen inside it. Done when an app
   spawned under it with no escape grant runs with its popups, windows and fullscreen inside its
   rectangle, tested on Linux.
2. Measure the hop the wrapper adds to the layout path
   (projects/be3/decisions/app_frames_split_into_layout_and_present.md) in a host frame.
