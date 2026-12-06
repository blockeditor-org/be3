# Layout as one shared tree

Depends on: plans/a_smaller_app_protocol.md, sections 2 (state the editor publishes), 4
(actions) and 6 (grants).

Every app gets the system's tabs, tool bars, panels, windows and popups, through one API that
serves every way they are used: a desktop whose windows are tabs (several windows in one
floating pane, or split side by side like a tiling window manager, arranged with the mouse), an
app's own panels (Photoshop's), and a browser's tabs, which the user can pop out and dock anywhere,
beside another app's. Panels and windows are not two feature sets: the same nodes and the same
rules serve both. The API is framework-independent: an app that is not beui can use it, and
nothing in it is a beui type.

## Today

The app protocol carries about 60 `Dock*` types. Each docked instance declares a whole tree
(`DockDeclaration`: splits, panes, groups, windows and bars), naming tabs by `DockTabPath`s through
its children; the host splices each declaration into its placer's in place of the tab the child is
in, up to the outermost instance, which holds the only state, draws every tab bar, and reports
what it hosts (`DockHosted`), which the app saves and sends back (`DockRequest::Restore`).
Bars are a concept of their own (`DockBar`, `DockBarPlacement`, `DockBarPlace`, `DockBarMove`,
`DockBarHide`, `SavedBarPlace`): a bar follows a tab, stays with a pane rather than a tab, shares
one placement across instances by key (`{block type}/{key}`), and is saved apart from the tree.
Panes carry about ten presentation flags (`icons_only`, `sidebar`, `bare`, `hide_empty_bar`,
`area`, ...), and the dock has modes (`DockMode`), covers, compact sizes and a count of restores.
guides/beui/docking.md describes it.

That an app publishes its layout and learns what the user did to it stays: Photoshop-like panels
need it. What goes is the rest.

## The tree

- **A view** is a leaf: something an app draws, placed by whoever holds the node it is in
  (decisions/views_with_exactly_one_placer.md).
- **A tab** stands for a document: its title, icon, unread count, whether it closes, its actions
  (the tab's "…" menu, plans/a_smaller_app_protocol.md section 4) and its restore id (below). Its
  body is any subtree: `Tab[View]` is a plain tab, `Tab[HSplit[DockBar, View]]` a canvas with a
  docked tool bar, `Tab[HSplit[Tab, Tab]]` a document holding two others. The body is laid out by
  the app that owns the tab, and may hold other apps' tabs, as the body owner's rules allow.
- **A stack** holds tabs, one shown at a time, shown either with a tab strip or as a bar (below).
  A stack of one tab with its strip hidden is an ordinary window's content.
- **A split** lays its children side by side or one above another, each sized proportionally,
  fixed, or to its content.
- **Floating children.** Any node may have floating children, each a subtree, positioned against
  the node either on one of its edges (a bar over the canvas: `View[DockBar]`) or freely (a window
  popped out of it). A floating child is shown only while its node is, so a bar popped out of a
  canvas tab hides when another tab is chosen, and it stays attached when the user moves its node
  elsewhere. The top-level windows are the root's floating children, so a window is not a kind of
  node.

What shows with what follows from containment: there is no reference from a bar, panel or window
to the tab it belongs to.

## Owners

Every node has one owner, whoever's tree it is in: the desktop shell for the top-level tree, an
app for the body of each of its tabs.

- **The window manager carries out gestures at once**, since a drag must not wait on an app,
  within rules the owner declared beforehand, per stack and floating child: which tabs it accepts
  (its own, any, none), whether a tab may leave, close or be popped out. It then reports the
  resulting tree to its owner.
- **The owner saves the tree** it was told, in its own settings or its document's view state, and
  may publish a new one at any time (to restore a saved layout, or switch between layouts).
- **A tab moving between trees changes owner**: the tree it left is told it went, the tree it
  joined that a foreign tab arrived.
- **A foreign tab is an opaque id.** Its owner holds nothing else of it: it saves the id, and
  publishing a tree with the id puts the tab back.
- **An app that publishes no tree** has its tabs placed in its placer's tree, which it then does
  not own; it hears only that a tab was closed or brought forward, and may ask for either.

The window manager tells each view which of its edges something floats over, and how far, in what
it tells the editor (plans/a_smaller_app_protocol.md section 2), so a canvas keeps what matters
clear of a bar over it. This replaces `DockHosted.covers`.

## Restore ids

Every tab has a restore descriptor, which the window manager holds and owners never see: a block
editor's tab is its editor and opening, a program window's is its executable (restored as the
placeholder with a relaunch button that kept windows already are,
decisions/kept_windows_store_no_program_arguments.md), and a third-party app's is its app id
and bytes the app supplies. A tab with none is gone after a restore.

Owners keep only the id, so the window manager keeps the descriptor of every id a saved layout may
still name, in the shell's settings; it may forget ids not asked for in a long time, and an id it
no longer knows comes back as an empty placeholder. Restore data never holds a secret, as kept
windows never hold program arguments.

## Bars

A bar is a stack shown as a bar: no tab strip, its length along its edge its view's content size,
and a grip its view draws, asking the window manager to start moving the stack from a press (the
same request a window that draws its own decorations makes; `begin_move` today). A docked bar is a
content-sized child of a split (`Tab[HSplit[DockBar, View]]`), a bar over a view a floating child
on its edge (`Tab[View[DockBar]]`), and a popped-out bar a free floating child. Each is shown with
its tab because it is inside it.

By default the owner keeps its bars inside its tab's body, so it always knows where they are: a
bar moved anywhere there stays the owner's, and the owner saves its place. Bars share no placement
across instances: a canvas saves where its tool bar went as a setting, and other canvases read it,
so an app chooses whether its bars follow each other, keeps several layouts, or switches between
them.

## Popups

Context menus, popovers, tooltips and sheets are not in the tree: they are transient, anchored,
and never arranged by the user. They stay anchored views
(decisions/anchored_views_for_everything_that_escapes_a_frame.md), behind the grant to show
anything outside the app's rectangle (plans/a_smaller_app_protocol.md section 6).

## The layout service

The window manager is one guest, which serves the layout interface over an area: the system's
instance serves the displays, under the shell. An app without the grant to show anything outside
its rectangle is spawned under an instance of its own, serving its placed rectangle, which spawns
the app with the app's grants and serves it:

- its tree: tabs, splits, bars and floating panes, inside the rectangle;
- its windows, as floating panes inside the rectangle;
- its anchored views (context menus, popups), drawn inside the rectangle;
- its fullscreen requests, filling the rectangle.

So every app can rely on the whole protocol being there, and no GUI library has to carry a docking
system of its own. The app's escapes are confined because what serves them has no grant to draw
outside the rectangle itself, not because an outer layer clips them correctly: a confined app is
contained by construction, which makes hardening easier later (plugins are trusted for now, so
nothing more is checked). Any other part of the app protocol that sometimes needs emulating goes in
this same guest, so an app is wrapped at most once.

The system's instance and the wrapping instance are the same implementation, beui's dock
(`beui-dock`, `beui-dock-state`) driven by the tree an app publishes, so they cannot drift apart.
The wrapper adds a hop to the layout path (decisions/app_frames_split_into_layout_and_present.md);
measure what it costs in a host frame.

## What goes

From the app protocol: `DockTabPath` and its paths through children, the splicing of a child's
declaration into its placer's, every bar type, bars saved apart from the tree and placed by key
across instances, pane presentation flags beyond the tab strip or bar, window nodes,
`DockHosted.covers`, the restore count, and `ChildContent::DockTab`, `ChildPlacement.docks`,
`ScreenRequest.docked` and `ViewPlacement::Dock` as far as they are only the splicing's.
`AnchorSpace`'s confined bounds go too (plans/a_smaller_app_protocol.md section 6).

## Done when

- The core app protocol describes layout with tabs, stacks, splits, views and floating children,
  owners' rules, opaque restore ids and the few events above, and nothing else of the dock.
- A browser app's tabs can be popped out and docked beside another app's, and take another app's
  tab in, with no docking code of the browser's own; a Photoshop-like app publishes its panels,
  hears what the user changed and saves it; the desktop groups and splits program windows as tabs;
  all through the same calls.
- An app without the grant to escape its rectangle gets all of that, its popups and windows
  included, inside its rectangle, from the layout service.
- guides/beui/docking.md, guides/apps/children.md and guides/desktop.md describe it, and a
  decision record replaces this plan.
