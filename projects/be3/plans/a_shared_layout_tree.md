# Layout as one shared tree

Depends on: projects/be3/plans/host_as_platform_adapter.md, step 43 (the surface as a grant), which
reworks the same parts of be-sdk-root and be-sdk-app-host.

Every app gets the system's tabs, tool bars, panels, windows and popups, through one API that
serves every way they are used: a desktop whose windows are tabs (several windows in one
floating pane, or split side by side like a tiling window manager, arranged with the mouse), an
app's own panels (Photoshop's), and a browser's tabs, which the user can pop out and dock
anywhere, beside another app's. Panels and windows are not two feature sets: the same nodes and
the same rules serve both. The API is framework-independent: an app that is not beui can use it,
and nothing in it is a beui type.

Each step rewrites be-sdk-api: run them one at a time, never in parallel with
projects/be3/plans/a_smaller_app_protocol.md's steps or projects/be3/plans/unified_serialization.md step 6.

## Today

The root runs no dock. The outermost one runs in the shell's own beui document: be-app-workspace
has one `DockHost`, be-app-desktop one per display. They are the window manager: they draw the tabs
and floating windows, and hold the window keys, the switcher, snapping, the areas of each display
and the bands that hide. be-sdk-app-host's `Docks` only splices what apps declare and routes what
they are told.

The app protocol carries about 60 `Dock*` types. Each docked instance declares a whole tree
(`DockDeclaration`: splits, panes, groups, windows and bars), naming tabs by `DockTabPath`s through
its children; the root (`Docks`) splices each declaration into its placer's in place of the tab
the child is in, up to the outermost instance, the shell's, which holds the only state, draws
every tab bar, and reports what it hosts (`DockHosted`), which the app saves and sends back (`DockRequest::Restore`).
Bars are a concept of their own (`DockBar`, `DockBarPlacement`, `DockBarPlace`, `DockBarMove`,
`DockBarHide`, `SavedBarPlace`): a bar follows a tab, stays with a pane rather than a tab, shares
one placement across instances by key (`{block type}/{key}`), and is saved apart from the tree.
Panes carry about ten presentation flags (`icons_only`, `sidebar`, `bare`, `hide_empty_bar`,
`area`, ...), and the dock has modes (`DockMode`), covers, compact sizes and a count of restores.
projects/be3/guides/beui/docking.md describes it.

That an app publishes its layout and learns what the user did to it stays: Photoshop-like panels
need it. What goes is the rest.

## The tree

- **A view** is a leaf: something an app draws, placed by whoever holds the node it is in
  (projects/be3/decisions/views_with_exactly_one_placer.md).
- **A tab** stands for a document: its title, icon, unread count, whether it closes, its actions
  (the tab's "…" menu, a `view-state`) and its restore id (below). Its
  body is any subtree: `Tab[View]` is a plain tab, `Tab[HSplit[DockBar, View]]` a canvas with a
  docked tool bar, `Tab[HSplit[Tab, Tab]]` a document holding two others. The body is laid out by
  the app that owns the tab, and may hold other apps' tabs, as the body owner's rules allow.
- **A stack** holds tabs, one shown at a time, shown either with a tab strip or as a bar (below).
  A stack of one tab with its strip hidden is an ordinary window's content.
- **A split** lays its children side by side or one above another, each sized proportionally,
  fixed, or to its content.
- **Floating children.** A node may have floating children, each a subtree, positioned against
  the node either on one of its edges (a bar over the canvas: `View[DockBar]`) or freely (a window
  popped out of it). A floating child is shown only while its node is, so a bar popped out of a
  canvas tab hides when another tab is chosen, and it stays attached when the user moves its node
  elsewhere. The top-level windows are the root's floating children, so a window is not a kind of
  node.

What shows with what follows from containment: there is no reference from a bar, panel or window
to the tab it belongs to.

## The window manager and owners

The window manager is to be the root guest (be-root, on be-sdk-root), which places desktop windows and
every app's views (be-sdk-window-stack), on
beui's dock (`beui-dock`, `beui-dock-state`) driven by the trees apps publish. No app runs a dock
of its own for this.

Every node has one owner, whoever's tree it is in: the desktop shell (workspace-ui, or the
desktop app) for the top-level tree, an app for the body of each of its tabs.

- **The window manager carries out gestures at once**, since a drag must not wait on an app,
  within the two rules the owner declares today: a stack that is `locked` keeps its tabs and takes
  no others, and a tab is `closable` or not. It then reports the resulting tree to its owner.
- **A tree carries a revision**, which grows with every change the window manager makes. An owner
  publishes against the revision it last heard; one published against an older revision is dropped,
  and its owner told the current tree. This replaces `epoch`, `seen` and `restored`.
- **The owner saves the tree** it was told, in its own settings or its document's view state, and
  may publish a new one at any time (to restore a saved layout, or switch between layouts).
- **A tab moving between trees changes owner**: the tree it left is told it went, the tree it
  joined that a foreign tab arrived.
- **A foreign tab is an opaque id.** Its owner holds nothing else of it: it saves the id, and
  publishing a tree with the id puts the tab back.
- **An app that publishes no tree** has its tabs placed in its placer's tree, which it then does
  not own; it hears only that a tab was closed or brought forward, and may ask for either.

The window manager tells each view which of its edges something floats over, and how far, in what
it tells the editor (`editor-context`), so a canvas keeps what matters
clear of a bar over it. This replaces `DockHosted.covers`.

## Restore ids

Every tab has a restore descriptor, which the window manager holds and owners never see: a block
editor's tab is its editor and opening, a program window's is its executable (restored as the
placeholder with a relaunch button that kept windows already are,
projects/be3/decisions/kept_windows_store_no_program_arguments.md), and a third-party app's is its app id
and bytes the app supplies. A tab with none is gone after a restore.

Owners keep only the id, so the window manager keeps the descriptor of every id a saved layout may
still name; it may forget ids not asked for in a long time, and an id it no longer knows comes
back as an empty placeholder. Restore data never holds a secret, as kept windows never hold
program arguments.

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
(projects/be3/decisions/anchored_views_for_everything_that_escapes_a_frame.md).

## Confined apps, later

An app without the grant to show anything outside its rectangle
(projects/be3/plans/a_smaller_app_protocol.md step 5) would be spawned under a layout service of its own, the same dock
serving only its rectangle: projects/be3/plans/deferred/confined_app_layout.md. Nothing here builds it; what
keeps it possible is that the tree, windows, anchored views and fullscreen are all asked of
whoever serves the layout interface, never of the host directly, and that a view's
`AnchorSpace.bounds` says where its anchored views may go.

## The desktop across the seam

What step 1 moves, and how the shell's part of it crosses. No message is for the desktop alone, and
no name says beui, a program or how the dock is built: another framework's root must be able to
answer it.

The root does these itself, so nothing crosses:

- **Window keys and the switcher.** The root binds them (projects/be3/guides/desktop/shell.md, Window keys),
  under workspace-ui too, where with one window they do nothing. Whether the system keeps Super
  (`SuperKeptWatch`) and whether the screen is locked (`ScreenLockedWatch`), which only the shell
  hears today, become the host's to tell the root, and are not offered to apps beside it.
  `DockHostLayout::window_actions` and `DockHost`'s `tab_keys` go.
- **Drop previews and Super+drag**, everywhere. `DockHost`'s `drag_modifier` goes.
- **Bands that hide.** Pushing against an edge, swiping, sliding and going again
  (be-app-desktop's `root/edges.rs`), with the edge input asked of the host. Which edges hide is
  already in the layout (`DockLayout.auto_hidden`), and there is no other setting.
  `offer_hidden_bands`, `reveal` and `set_covered` go.
- **Areas.** Each display's view declares a dock of its own, as the shell runs one each today: the
  first the windows and its bars, the others their bars alone. The root placed those views, so it
  knows each one's display and what its bars leave free. `set_areas` goes.

These cross as they do for any joined dock: showing and focusing a tab, a window's rectangle and
whether it is hidden, full screen (the root fills the display, so the shell works out no
rectangle), phone mode (`DockHosted.mode` and `shown`), and placing, dragging and hiding bars.

These are added:

- **Placing a window** (`DockWindowPlace`): one request, naming a tab of the window and one of
  hidden, snapped (which part) or at a rectangle, the last two with their display. Hiding,
  opening maximized and moving to another display are all this. What the root reports of a window
  says the same of it. Step 2 removes the request: an owner then publishes a tree.
- **The dock's free area** in what the root reports, in the points of the view: what its docked
  bars leave, which the shell keeps its toasts, level display and bar panels inside.
- **On a tab**: the group it belongs to (whose next window a key goes to), a notice, its picture,
  and whether it may go full screen. Back to its owner: that the tab was called for attention.

## Steps

1. **The root runs the outermost dock.** The shells declare theirs through the seam joined docks
   already cross (`DockDeclaration`, bars included), so a shell is an app like any other, and the
   dock they ran moves to the root: its behaviour and its drawing both. No new layout types. What
   the desktop needs across the seam is under The desktop across the seam. The snapshots of what
   docks draw move to one place, where the root draws them; the shells' own tests check what they
   declare, and be-sdk-test gets no dock. Done when no app but be-root builds a `DockHost` for a
   dock of its frame, and the desktop and workspace-ui pass their host tests.
2. **The tree and bars.** The protocol's layout types become tabs, stacks, splits, views and the
   root's floating windows, with revisions (The tree, The window manager and owners); bars become
   stacks in the same step (Bars), with the floating children on a node's edge they need, so there
   are never two trees. The root reports the tree to the shell, which saves it; the canvas's tool
   bars move onto stacks, their places saved as settings. Apps that publish no tree get their tabs
   placed in their placer's. Done when the desktop, workspace-ui and the canvas run on it with
   their host tests passing. Touches be-sdk-api, be-sdk-app-host, be-sdk-root, be-root,
   beui-dock*, be-sdk-beui and the shells. Depends on: step 1.
3. **Apps' own trees and foreign tabs.** An app publishes the tree of each tab's body, hears what
   the user changed and saves it; tabs move between trees and change owner, foreign tabs kept as
   opaque ids. Done when a browser-like test app's tabs pop out and dock beside another app's and
   take another app's tab in, with no docking code of its own, and a Photoshop-like test app
   publishes panels and restores them. Depends on: step 2.
4. **Restore ids** (Restore ids). Done when a restart restores every tab of a saved layout or
   an empty placeholder for an id the window manager forgot. Depends on: step 2.
5. **What goes.** From the app protocol: `DockTabPath` and its paths through children, the
   splicing of a child's declaration into its placer's, every bar type, bars saved apart from the
   tree and placed by key across instances, pane presentation flags beyond the tab strip or bar,
   window nodes, `DockHosted.covers`, `DockWindowPlace` (step 1), and `ChildContent::DockTab`,
   `ChildPlacement.docks`, `ScreenRequest.docked` and `ViewPlacement::Dock` as far as they are
   only the splicing's; beui's `KeepAlive` `awake` keys, which exist only for a joined dock's
   holder. projects/be3/guides/beui/docking.md, projects/be3/guides/apps/children.md and projects/be3/guides/desktop.md describe the
   new layout, and a decision record replaces this plan.
   Depends on: steps 2 to 4.
