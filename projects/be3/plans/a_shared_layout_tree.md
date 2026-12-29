# Layout as one shared tree

Depends on: projects/be3/plans/nested_tabs.md, which changes the same dock.

Every app gets the system's tabs, tool bars, panels, windows and popups, through one API that
serves every way they are used: a desktop whose windows are tabs (several windows in one
floating pane, or split side by side like a tiling window manager, arranged with the mouse), an
app's own panels (Photoshop's), and a browser's tabs, which the user can pop out and dock
anywhere, beside another app's. Panels and windows are not two feature sets: the same nodes and
the same rules serve both. The API is framework-independent: an app that is not beui can use it,
and nothing in it is a beui type.

Each step rewrites be-sdk-api: run them one at a time, never in parallel with
projects/be3/plans/a_smaller_app_protocol.md's steps, projects/be3/plans/unified_serialization.md step 6 or
projects/be3/plans/nested_tabs.md's steps 4, 5 and 8, which change the dock.

## Today

The root runs the outermost dock (projects/be3/guides/desktop/window_manager.md): it holds the state
and draws the tabs, bars and floating windows of whatever the session's editor declares, one dock
over every display, and holds the window keys, the switcher, snapping, each display's work area and the
bands that hide. The shells declare theirs through the seam any joined dock crosses.
be-sdk-app-host's `Docks` splices what apps declare and routes what they are told.

Each docked instance owns a layout tree of `DockTreeNode`s, which it and the root change with the
same `DockEdit`s (PROTOCOL.md, "Docks cross apps"), and which the app saves. What its tabs look
like it declares apart (`DockDeclaration`), naming tabs by `DockTabPath`s through its children;
the host splices those looks into its placer's, and the root holds the only state, draws every tab
bar, and reports what it hosts (`DockHosted`).
Bars are a concept of their own (`DockBar`, `DockBarPlacement`, `DockBarPlace`, `DockBarMove`,
`DockBarHide`, `DockArranged`, `SavedBarPlace`): a bar follows a tab, stays with a pane rather than a tab, shares
one placement across instances by key (`{block type}/{key}`), and is saved apart from the tree.
Panes carry about ten presentation flags (`icons_only`, `sidebar`, `bare`, `hide_empty_bar`,
`area`, ...), and the dock has modes (`DockMode`), covers and compact sizes. A floating window is
a node (`DockNodeKind::Window`).
projects/be3/guides/beui/docking.md describes it.

That an app publishes its layout and learns what the user did to it stays: Photoshop-like panels
need it. What goes is the rest.

## The tree

- **A view** is a leaf: something an app draws, placed by whoever holds the node it is in
  (projects/be3/decisions/views_with_exactly_one_placer.md).
- **A tab** stands for a document: its title, icon, unread count, whether it closes, its actions
  (the tab's "…" menu, a `view-state`) and its restore id (below). Its
  body is any subtree: `Tab[View]` is a plain tab, `Tab[View, Bar]` a canvas with a
  tool bar, `Tab[HSplit[Tab, Tab]]` a document holding two others. The body is laid out by
  the app that owns the tab, and may hold other apps' tabs, as the body owner's rules allow.
- **A stack** holds tabs, one shown at a time, with a tab strip.
  A stack of one tab with its strip hidden is an ordinary window's content.
- **A split** lays its children side by side or one above another, each sized by share or in points.
- **Attached children.** A node may have attached children, each a subtree, placed against
  the node beside or over one of its edges (a bar) or freely (a window
  popped out of it). An attached child is shown only while its node is, so a bar popped out of a
  canvas tab hides when another tab is chosen, and it stays attached when the user moves its node
  elsewhere. The top-level windows are the root's free children, so a window is not a kind of
  node.

What shows with what follows from containment: there is no reference from a bar, panel or window
to the tab it belongs to.

## The window manager and owners

The window manager is the root guest (be-root, with be-root-desk), on
beui's dock (`beui-dock`, `beui-dock-state`), to be driven by the trees apps publish.

Every node has one owner, whoever's tree it is in: the desktop shell (workspace-ui, or the
desktop app) for the top-level tree, an app for the body of each of its tabs.

- **The window manager carries out gestures at once**, since a drag must not wait on an app,
  within the two rules the owner declares today: a stack that is `locked` keeps its tabs and takes
  no others, and a tab is `closable` or not. It then reports the resulting tree to its owner.
- **Both ends change the tree by edits**, each saying how many of the other's it was made with. The
  window manager's stand; an owner's that touches what the window manager changed since is dropped
  at both ends alike, and the owner works what it declares into the tree again.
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

A bar is a leaf of its owner's tree: a view whose parent is the node it serves and whose place says where against it,
`at an edge` (which one, `over` it or `beside` it, its alignment and its rank there) or `free`, popped out. The node is a
tab, as an app declares it, a stack, once the user dropped the bar on that pane, or a display of the outermost dock. There
is no stack around a bar: nothing would ever be a second tab of it. It draws its grip itself and asks for a move from a
press, as today.

- **Shown with its node**, and moved, joined, parted and saved with it. No list of bars beside the tree says so.
- **Rank** orders the bars of one edge and alignment. A node's band lies outside those of the nodes inside it, so no order
  is kept between the bars of two owners.
- **It stays in its owner's tree.** It drops on any pane of that tree, one that holds another app's dock included, which it
  then goes around. It doesn't drop on a pane inside that dock.
- **Where its node is gone**, it is at the one its owner declared.
- **The same in every instance** comes from the saved layout alone, which is by block type already and followed by every
  open instance (`docked/saved.rs`).
- Its size, and whether a menu of it is open, change without the tree and stay in the declaration.

What goes, counted in dev at eae6a18335 as whole functions and types with their comments:

| What | Lines |
|---|---|
| beui-dock-state: finding the pane a bar is on through the joined docks (`pane_under`, `first_pane_tab`, `bar_pane`, ...), numbering and placing by slot, sharing by key, `adopt_bar_placements`, `DockBarPane`, about half of the moves | 370 |
| beui-dock-state: bars copied apart in `spec`, `reconcile`, `snapshot`, `joined` | 70 |
| beui-dock: panes named through docks (`reach`, `path_of`, `resolve_bar_panes`), `declared_bars` in part | 90 |
| beui-dock-host: one window for all bars of a key | 100 |
| be-sdk-api: `DockPlacedBar`, `DockBar`'s owner, place, pane, display and kind, `PlaceBar` and `HideBar` (edits of the tree then), bars in `splice.rs` | 215 |
| be-sdk-app-host: bars parked while another's show (`Parked`, `shown_bars`, `returning`) | 110 |
| be-sdk-beui-dock and be-sdk-beui: their conversion, `SavedBarPlace` | 135 |

About 1,100 lines, for some 300 new ones, and up to 700 lines of tests of rules that go. The 1,600 lines of
`unstyled/bars.rs` that carry a bar, choose its slot and draw bands, floats and windows stay, as do `Auto-hide`, a bar's
display and `DockArranged` for the rest of what it holds (compact sizes, hidden bands, openers).

What a person sees differently:

- Two canvases side by side with popped out tools have a window of tools each, not one that follows the one used last.
- A bar moved in one canvas moves in the others once the layout is saved, not in the same frame.
- A bar of a tab in which another dock is joined goes around all of that dock, not around its first pane. No app declares
  such a bar today; one whose child takes its frame gives its bars up to the child's, as now.
- A bar can't be dropped on a pane of an app inside its own, nor among that app's bars.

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

## Steps

2. **Bars in the tree** (Bars). The tree is there (Today). Four parts, each landing alone, in this order:
   1. **A window for each popped out bar.** `share_bar_placement`, `followed_bar`, `bar_windows`, `SharedBar` and
      `DockBar.kind` go. The desktop places a new display's bars as the first one's itself, in place of `like` and
      `adopt_bar_placements`. Done when two open canvases follow each other's tool bar through the saved layout alone.
      Crates: beui-dock*, be-sdk-api, be-sdk-beui*, be-app-desktop.
   2. **A bar stays with its own dock.** `DockBarPane.via`, slots, `SavedBarPlace`, `bar_depth` and the `Registry`'s
      paths go, and a bar of a tab with a dock joined goes around the dock. Done when the bars of a dock and of one
      joined in it come back in place after a restart with neither naming the other. Crates: beui-dock*, be-sdk-beui.
   3. **Bars as leaves of `DockState`.** `Vec<Bar>`, `DockSpec::bars` and what copies them go; bars are attached to a
      tab, a pane or a display and move with it. The protocol is as it was, made from the tree in `convert.rs`.
      Nothing looks different. Crates: beui-dock-state, beui-dock, beui-dock-host, be-sdk-beui-dock.
   4. **Bars as nodes of `DockTreeNode`**, with a place at an edge. `DockPlacedBar`, `PlaceBar`, `HideBar` and the
      parking in be-sdk-app-host go; `MoveBar`, which starts a drag, stays. Done when the desktop, the workspace and the
      canvas run on it with their host tests passing. Crates: be-sdk-api, be-sdk-app-host, be-sdk-beui*, be-root.

   Parts 1 and 2 remove over half of the lines and change what a person sees. Parts 3 and 4 wait until apps publish their
   own trees (step 3): what they give is that a bar needs no rule of its own in a join, a restore or an edit.
3. **Apps' own trees and foreign tabs.** An app publishes the tree of each tab's body, hears what
   the user changed and saves it; tabs move between trees and change owner, foreign tabs kept as
   opaque ids. Done when a browser-like test app's tabs pop out and dock beside another app's and
   take another app's tab in, with no docking code of its own, and a Photoshop-like test app
   publishes panels and restores them. Depends on: step 2.
4. **Restore ids** (Restore ids). Done when a restart restores every tab of a saved layout or
   an empty placeholder for an id the window manager forgot. Depends on: step 2.
5. **What goes.** From the app protocol: `DockTabPath` and its paths through children, the splicing
   of a child's declaration into its placer's, pane presentation flags beyond the tab strip, window
   nodes, `DockHosted.covers`, `DockWindowPlace` (an owner then publishes a tree), and
   `ChildContent::DockTab`, `ChildPlacement.docks`, `ScreenRequest.docked` and `ViewPlacement::Dock`
   as far as they are only the splicing's; beui's `KeepAlive` `awake` keys, which exist only for a
   joined dock's holder. projects/be3/guides/beui/docking.md, projects/be3/guides/apps/children.md
   and projects/be3/guides/desktop.md describe the new layout, and a decision record replaces this
   plan. Depends on: steps 2 to 4.
