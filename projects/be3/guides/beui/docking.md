# Docking and windows

The dock is beui's workspace layout and window manager: panes split from one another, a tab bar on
each, tabs dragged between panes, into groups and out into floating windows, tool bars, dialogs
hung from tabs, and a stacked one-screen mode for phones. The second half of this file is the
multi-window document underneath: how a program shows several top-level windows and how a host
opens them.

The demo's Docking, Dock bars and Window manager pages (`projects/be3/crates/beui-demo`) exercise most of what
follows.

## Crates

- **beui-dock-state**: `DockState`, plain data with no reactivity: surfaces (the main one and one
  per floating window), splits, panes (leaves), tabs, groups, locks, history, the switcher, bars,
  joined groups. `layout_surface` turns a surface into rectangles. Most behaviour is tested here,
  without a document.
- **beui-dock** (the client): the declaration components, `DockingLayout`, `DockDocuments`, the
  per-tab controls (`use_dock_tab()`, `use_dock_bar()`, `dock_menu`), an empty pane's
  `use_dock_pane()`, and the seam to a host
  (`link.rs`).
- **beui-dock-host**: `DockHost`, which lays out and draws a declared dock and owns the drags, the
  keyboard, the window manager (`unstyled/hosting/`), bars, dialogs, fullscreen and the switcher.
  `unstyled::DockHost` paints nothing; `styled::DockHost` draws it.

## Declaring and hosting

A `Docking` only declares: its children describe the starting layout and the full set of tabs. A
`DockHost` above it lays the dock out and draws it where the `Docking` is. An editor's frame already
has one (be-sdk-beui), so an editor writes only the `Docking`; a program, test or shell that needs
the host's settings (`drag_modifier`) or its `DockHostLayout` puts one around its `Docking`.
A `<ListItem>` that places the dock, and `@test_id` and `@node_ref`, go on the `DockHost`.

```rust
let layout = DockingLayout::<Key>::new();
let host = DockHostLayout::new();
view! {
    <ListItem grow=1.0><DockHost layout=host>
        <Docking layout>
            <DockSplit id="root" size={SplitSize::Fraction(0.25)}>
                <DockPane id="files"><DockTab id=Key::Files title="Files"><Files /></DockTab></DockPane>
                <DockPane id="editors" empty={move || view! { <Nothing /> }}>
                    <ForEach value={open}>|key: Key|
                        <DockTab id=key title={title_of(key)} on_close={move || close(key)}>
                            <Panel key />
                        </DockTab>
                    </ForEach>
                </DockPane>
            </DockSplit>
        </Docking>
    </DockHost></ListItem>
}
```

Two handles: `DockingLayout<K>` is the client's, keyed by the caller's `DockKey` (where everything
is, `show`, `focused`, `mode()`, `snapshot`/`restore`, bars by key, fullscreen);
`DockHostLayout` is the host's, keyed by `TabId` (`DockingLayout::tab_of` converts): its area and
covers, its windows and the window manager, the switch. `layout` is optional: a `Docking` given none
makes its own. The declarations take no key type: a tab's `id` is a `DockId`, which any `DockKey`
passes as. A dock read through a `DockingLayout<K>` keys every tab it gives an id with a `K`
(debug builds assert it); a tab left without one has no key there. Tabs, dialogs and bars share
one id space: declaring two with the same `id` in one dock is a bug, and the dock asserts against
it in every build.

**Defaults.** Whatever a declaration leaves out, the dock derives, so a layout says only what
differs (an editor's stage and side panel are about ten lines, projects/be3/guides/apps/editor.md):

- A split's and a pane's `id` is its place under its parent (`0`, `0.1`), a stage's `stage`, and a
  tab's its pane's key and its title (`0.1/Inspector`). A node keeps the key it derived while it
  is declared, and one that takes a key some node already holds steps past it (`0.1#1`), so a
  node a `Show` brings in front of another derives a key of its own, which depends on what was
  declared first. Give an `id` to what a saved layout, a test or the code names. A tab with a
  derived id has no key in a `DockingLayout<K>`, and its typed snapshot leaves it out.
- `stage` marks an editor's stage (`DockPane`): bare, its one tab untitled (a joined dock is named
  after the tab it joined), focused when the dock starts unless `Docking`'s `focus` names a tab, and
  what the gathered mode keeps. A dock with a stage is an editor's layout: every pane is locked,
  and the body of each tab outside a bare pane is the standard panel (a `Scroll`
  filling it, padding inside, `DockPanel` in `styled.rs`) unless the tab is `bare`.
- A split left with one child is that child.
- `first_page_of` names a tab of another pane (`DockPane`) whose first page this pane's is. From
  `BESIDE_WIDTH` of the tree the pane is in, it stands beside the others with no bar, takes no tab
  and can't be moved, and the named tab stays in the dock's main window. Narrower, the layout leaves
  it out: the first bar starts with a button, which shows it laid over the panes for as long as it
  then has the focus, or until something is carried out of it (`unstyled/beside.rs`). The state
  hears nothing of a width: where the pane left out has the focus there, the tab shown beside it
  acts as the focused one. However wide it is dragged, it leaves the panes `MIN_BESIDE_LENGTH`.
  Where one tab shows at a time it is the page beneath those over the named tab, and stands for that
  tab while nothing lies over it and nothing opened it (`DockState::stacked_as`). None of it is
  saved but the focus and the split's width. A dock declares one such pane at most.
- A split with no `size` gives `SIDE_PANEL_WIDTH` to the side without the stage, and halves when it
  has none.

**Reconciling.** The declared tabs are the whole set: a tab the code stops declaring is closed, one
it starts declaring is placed (beside the tab declared before it, or the tab of several that is in,
else the nearest open declared tab, else a declared window, else a window of its own) and shown,
since it was just opened. Tabs a restored layout lacks are placed behind instead: a pane goes on
showing what it did, and one that showed nothing shows its first declared tab (or `active`).
What is asked of a tab not declared yet (`DockingLayout::show`, `open`, `give_keyboard`) waits for it,
until the person goes to another.
Closing is a request: `on_close` gives the tab a close button (the tab's only pointing-hand cursor),
a pane or window whose every tab has one gets a close button on its bar too, even with a single tab,
and the tab goes only when the caller stops declaring it. A tab's `unread` shows beside its title as
a `CountBadge`, labelled "N unread", when it is not zero (what is unread in a block tab's block), and
`notice` stands in for the title while there is one. `group` names the tabs whose windows are
stepped through together, and `may_fullscreen` puts Full screen in the tab's menu. `may_rename` has a
double click on the tab, or F2 while the focus is in its row, edit its title in its place, where that
shows; `on_rename` hears the name typed, and the tab's page has the keyboard again. All of it travels
across apps with the title (`dock-tab`). Two traps follow:

- A tab whose declaration disappears for a moment (a `Show` that flips, a `ForEach` rebuilt from new
  keys) is closed and loses its place, history and panel. Keep each tab's declaration in one stable
  place.
- Restore a layout before the effects of the write that declares its tabs run (writes made together
  with no `flush()` between qualify); a tab not declared when the dock reconciles is closed.

`DockingSnapshot::parts` takes a layout apart into its tabs, each with its documents, panes and way back;
`DockingLayout::put_back`, called as `restore`, has those of one's documents that are declared next lie as they
did, in a tab just opened, where the first of them is declared (`DockSpec::putting_back`).

Every container's id is saved with the layout, so a saved layout finds its panes after the code
changes.

**Saving.** `DockingSnapshot` has no serialized form of its own. To save one, use be-sdk-beui's
`SavedDockLayout::of(snapshot)`, the nodes of the app protocol's layout tree and its
`DockArranged`. Saved: what each tab is declared as beside its id in the dock (which differ once a
tab of a dock joined below has the number), the tree, the
order tabs were shown, history, what is unlocked, bars and compact sizes. Not saved: a
switch in progress, fullscreen, window snaps, hidden windows and dock dialogs.

**Documents.** A tab's key names the tab, not what it shows. Lists that open what they name into
tabs (the demo's catalog) use `DockDocuments` with `DockDocumentTabs`
and `DockDocumentBody`, which reuse the last-shown slot (unless Ctrl/Cmd asks for a new one) and
rebuild a body only when its document changes.

## Panels, focus and keys

A tab's panel is built the first time the tab is shown and belongs to the dock, not the pane: the
dock holds one `KeepAlive` and each pane shows a panel through a `Kept` keyed by its tab (bars'
panels likewise), so the panel keeps its nodes, scroll, caret and state when hidden, dragged,
floated, or switched between tiled and stacked. A panel no view shows is paused, not laid out and
not read by a screen reader; it is dropped once its tab leaves the dock. The panel of a tab whose
own dock joined this one is in `KeepAlive`'s `awake`, so it keeps running, and so is every bar's,
whose content may answer keys while its band is hidden. A bar the dock lends a host (`DockHost`'s
`bars`, as an app's editor lends its bars to its root) is that same panel wherever it shows: the
host's body for it is a `Kept` of the dock's `KeepAlive` (`State::lent_bar`, `Kept`'s `within`), and
its control is `DockBarControl::joined`, hosted while the host holds it and local otherwise. It is
measured by that panel (`DockBodies::lent`) from the frame that declares it, so the host shows it as
soon as it holds it. The host's views of the bars come some frames after its word that it holds them,
so the dock shows each itself while the host has no view of it (`DockBodies::shows`,
`HostInner::bars_taken`), where the host last had it (`DockHostLayout::place_bars_as`). A bar whose
body another draws than the dock's own document says how it is drawn (`DockBarControl::body_drawn`):
unmeasured it takes no room, and carried or dropped where it lies the other way it goes there once it is
drawn so, each bar waited for by itself (`Lifting::lies`). A panel's `kept_shown()` is the dock's
own, not its `Kept`'s: a pane showing another tab, or building its view again, does not make a
dock joined from it let go. A view of a tab's content that takes the
keyboard while no pane or fullscreen view shows its panel (an app putting it back on a popup's
trigger as a press on another tab closes the popup) does not show the tab again; the back preview,
which only pictures the page a back gesture goes to, does not count. Tab content is built inside the dock's
`KeepAlive`, so a `Kept` in it with no `KeepAlive` of its own joins the dock's, which keeps only
the dock's keys: give it its own `KeepAlive`.

Pressing a pane's chrome (bar, tab, grip) gives the keyboard to the tab it shows: the bar is an
`Interactive` with `press_focus=false` (projects/be3/guides/beui_keyboard.md) and
`beui-dock-host/src/unstyled/keyboard.rs` puts the focus back where that tab last had it, or on its
first focusable. Content whose keyboard lives in another document (a program's window, a child
block) follows `DockTabControl::keyboard` and `brought_forward` and asks its host for the keyboard
in its placement (`keyboard-ask`, projects/be3/guides/apps/children.md, Focus). The other way, when
such content takes the focus there it shows its tab (`DockTabControl::content_focused`) or, in an
empty pane's view, focuses that pane (`DockPaneControl::focus`), which brings the window in front.
`content_focused` also records that the tab's content has the keyboard, until this document or an
empty pane takes it, so a dock that stops showing the tab hands the keyboard to the tab shown in its
place, as it does for focus inside its own panels. A pane switching between joined editors' groups
builds the shown group's body anew, which hands on nothing, so the switch hands it on itself: Next
and Previous tab and document from the entry that held the keyboard to the tab the newly shown entry
shows (`State::hand_on`), and a press on a group's tab to the tab that group shows
(`chrome_pressed`). A focused empty pane in a joined group has no tab, so
`DockState::focused_or_host` stands the group's host tab in for it: that is what
`DockingLayout::focused` and `DockHosted::focused` report.

The dock's tab commands are actions (`tab_actions` in `beui-dock-host/src/unstyled.rs`), so a
command palette lists them. Next tab and Previous tab walk the tabs of the focused pane and those
split beside it in the same area, from the one shown last (`DockState::walk_tabs`): the first press
fixes the order, and letting go of Ctrl, Alt and Super ends the walk, so tabs passed over do not
count as shown. A tab shown another way meanwhile (a click, one just opened) starts a new walk at
the next press. Next document and Previous document walk the documents of the focused pane inside a
tab of several, in the order of its bar. Split right, Split down and Close tab act on what the
focused pane shows. For a joined editor's stage that pane is the one its group stands in
(`DockState::standing_leaf`). The four are bound to `DockHost`'s `tab_keys` (`DockTabKeys::CTRL`,
Ctrl+Tab and Ctrl+PageDown, back with Ctrl+Shift+Tab and Ctrl+PageUp, by default; the root passes
Super's over programs, which keep Ctrl's) at `KeyAt::Window` with `.capture()`: they work from
inside a text input and, as intercepted keys (projects/be3/guides/beui_keyboard.md), over an
embedded editor's view, which is how workspace-ui walks its tabs while an editor has the keyboard.
They are enabled only while the focus is in the dock: in its area (a `DockDialog` included), in one
of its floating windows, or on no node of its document, as when an app's view or a program's window
holds the keyboard. So a `Dialog`, sheet or menu outside the dock keeps them from switching the tab
under it, and of several docks in one document the one holding the focus takes the key. Close tab is on Ctrl+W the same way
(a browser keeps it for its own tab). A dock in
another document (an editor whose dock stands alone, not joined) hears them only when the shell's
dock does not take them first: while the shell's focused pane has several tabs, the shell walks
those. The dock binds no other key: the switcher and window actions are actions whoever hosts it
binds.

## Modes

The dock picks its mode from its own size (`DockingLayout::mode()`; the workspace reads it to know
it is on a phone; thresholds are the styled `Docking`'s `NARROW_WIDTH`, `SHORT_HEIGHT` and
`PHONE_LANDSCAPE_WIDTH`):

- **Stacked** (`DockMode::Stacked`): the focused tab fills the whole dock, and the dock's own stacked
  bar floats over it, a `Chrome` pane, its size offered to the page as insets (core.md, Insets): a scroll and
  a surface with `fill_insets` (the standard panel, a band of bars) run on beneath the bar, and the
  rest is laid out below it. On a phone the page fills the screen, as what the system covers at its
  edges is offered with the bar's: the page fades out from beneath the bar's edge to the screen's, so
  that the clock is read over it (on e-paper, which fades nothing, it ends above the bar). The bar comes before the page for the keyboard, and has
  back and the page's icon and title, with an arrow behind it, which opens the switcher, a sheet. Beside the title there is room
  for one pinned icon, the menu's first (Undo); the rest are in the menu (`ToolbarRoom::Named`). As a page
  slides, held or by itself, the bar goes with it all the way (`BarEnds`): the pieces beside the title grow
  and shrink from those of one page to those of the other, and one title is gone before the other comes. On e-paper it is of one page
  up to the middle and of the other from there. A joined editor's stage (the one
  bare pane of its group) is named and listed as the tab its dock took the place of
  (`DockState::standing_in`), so a document reads as itself. The bars `Beside` a tab have no band:
  they float over its page as those `Over` it do, drawn alike (`DockBarControl::floats`), cut
  into pieces as the stacked bar is (`DockBarControl::over_stacked`; components.md), and what
  they take of its edges is offered to the page as insets (`DockBarredOver`). Those `Over` it are not:
  the page hears of them as `covers`. Over an edge the bars share it (`Taken`), those along the
  top and bottom before those along the sides, which keep out of the corners the others reach into (but for those over a whole display, `DockBarOverlay`). No tab bars or
  windows, but the whole state is kept, so widening tiles it again. Locks are ignored while
  stacked.
  Two panes of a tab may show together (`unstyled/halves.rs`, `DockState::halves`): the one with the
  focus and the one of that tab shown last before it, one above the other, or side by side where the dock is
  wider than high, each a page with its own bar, back and swipes. A `DockDrop::Half` makes them: a card held in the switcher
  and let go on a half, for which the page parts as panes do for a tab, or Put beside in its More. Of the cards of a
  half's switcher, the tab's own documents show in that half (`put_in_half`), out of a third pane too, which it leaves
  for that half's; one the other half shows is gone to there, as only carrying it swaps the two; and any other tab, open
  or closed, is gone to. The test ids of a half's bar start
  with `dock.halves.first` or `dock.halves.second`, those of the bar of what is carried over one with `dock.drop`.
  A page's own bars are in its half, and those of the docks around both around the two (`owners_of_both`). The page that stays goes on from where it was drawn as one becomes
  two and back (`Parting::goes_on_as`). The share of
  the first is kept by the tab's group (`DockSpec::together`, `DockTabHold::Together`), apart from the split's own size, and pulling
  the divider to an end only forgets it, as going to the tab from elsewhere does. What covers the window's edges is
  taken from the room both share, so the on-screen keyboard leaves both in sight.
- **Gathered** (`DockMode::Compact`): a compact tree with a bare stage pane (an editor's stage,
  `DockState::stage_of`) keeps the stage and gathers every other pane's tabs into one foldable pane
  below or beside it. Its sizes are saved apart from the tiled ones (`DockCompact`), so switching
  sizes mixes neither.

## Menus and pinned actions

A tab hands the dock its menu with `dock_menu(items)`, shown behind More; actions marked `.pin(..)`
go into the bar. A horizontal bar too narrow for labels (a pane under `ROOMY_BAR`, or a phone's
stacked bar) leaves `Pin::Label` actions to More; an icons-only sidebar shows them as icons, and leaves one with no glyph to More. A menu is data, not a node, so a dock showing another app's tabs draws it from rows
it was sent (`ActionBuilder::detached`) and passes the pick back. `unstyled::ToolbarActions` does the
split between bar and More for any `Toolbar`.

`Docking` adds a submenu, Panes and tool bars (`dock.shown`), to the menu of the frame around it
(`menu_scope`), which turns on and off what the dock declares (`beui-dock/src/listed.rs`): in a dock
with a stage, each tab beside it with a title and no `on_close`, and each `DockBar` with a `title`,
each ticked while it is on. They are the actions `dock.show.<id>`, so the palette has them too. A
tab or bar that comes and goes by itself (a selection's bar, a find bar) gets an `on_close` or no
`title`, and isn't listed. A pane that is off isn't declared to the dock's host, and a bar is hidden,
so neither takes room. `starts_shown=false` has a pane start turned off; it has a close button, and
closing it turns it off. `DockingLayout::show` and `open` turn a pane on, `turn_off` off. Which panes
are off is the `Docking`'s own state (`DockTurned`) with the sizes their splits were dragged to, which
be-sdk-beui keeps with the layout (`SavedDock`); a bar's is in the layout.

A pane's tab strip scrolls when its tabs do not fit. The face's `strip` gets the tabs and, as
`DockStripHandle::menu`, a row for every tab that shows it, with the tab's icon (the shown one chosen, marked at the row's end); the styled strip
fades the edge tabs lie past and, while any are hidden, ends in an All tabs button
(`dock.<id>.all-tabs`, rows `dock.<id>.all-tabs.tab.<tab>`) with that menu, since a fade ending on
the gap between two tabs shows nothing. Showing another tab, from that menu or a key, scrolls it into
view. The shown tab stays in sight as the strip or its tabs change length (the pane narrowed, a tab
renamed), until a scroll leaves it: `DockTabBar` is told the strip's scroll
(`DockStripHandle::on_scroll`, which a face passes to the scroll it makes), where a change of offset alone is a
scroll and any other a change of lengths.

## Back and the switcher

Back goes from a page to what it was opened from (`DockState::openers`), closing the page it leaves
unless its tab says `back_closes=false` (a program's window, whose close ends the program), both are
documents of one tab (not a document's side pane, below), or it was open before it was opened from there (`DockGoingBack::Stays`). With it
close the documents opened from it, and from them, that are still in its tab. Where a dock joined in a tab's place, the page is that whole document, seen from outside it
(`DockState::left_going_back`). **Opening** and **switching** are two things:

- `DockingLayout::open` (`DockRequest::Open`) opens a tab from the one shown, or from the one that holds
  the link followed (`open_from`), whether the dock had it or not: a link, a file, the profile menu's Settings. A tab newly declared that comes to the front is opened so by
  itself.
- `DockingLayout::show` (`DockRequest::Show`), the switcher, a tab bar and the tab keys switch to a tab:
  it keeps the back it had, or none.

Neither moves the keyboard into the tab where it is elsewhere, in the files that opened it.
`DockingLayout::give_keyboard` (`DockRequest::GiveKeyboard`) does, for one the person goes on in: a double
click on a file (`Editor::open` of an `OpenRequest` that goes to it).

Opening a page the one shown was itself opened from, however far back, goes back to it, so back always
ends. Those between stay open. One gone back from or past that stays open forgets what it was opened from,
so whoever switches to it has no back there, except a document left in the tab of the one that opened it, which
still leads there however it is shown again. A page that closes hands what it was opened from to those opened from it.
The root holds the openers and gives each dock those of its own tabs (`DockArranged::openers`), which a
saved layout keeps. Closing the tab shown shows the one shown before it.

Bars over a page (`DockBarPlacement::Over`) lie over the page alone: a panel that says something over its
page's top (the workspace's lines that a block is linked elsewhere, deleted or lost by an update,
said once in a joined dock, over the document's page, or while no page of it shows over a panel of
its) tells the dock how far down the page is clear (`dock_page_top`), and the bars float below that.
The root says so of each body by where the session placed the joined dock's tab in it and the insets
it gave that, as a settle finds that changed (`Children::take_page_tops`).

A stacked dock builds the page back leads to beneath the one shown, and shows it there, covered, until what it holds opened (`dock_opening`, by which a panel, a tab's or a bar's, says something of
it opens only while shown); then it is hidden like any tab, so it costs no frames and going back shows
it at once, also in a dock restored on another page.

A page opened in a stacked dock slides in over the one it was opened from, from the frame it is opened
in, while what it holds opens (`arriving.rs`). Its body and its menu come once the page is whole
(`State::whole`), its bars too, in place wherever the slide is; until then a cover takes its presses, a plate where the dock
is glass, so that the bar shows it and not the page beneath. One still opening
as it comes to rest says that it loads, and a moment later (`LOADING_GRACE`) is uncovered as it is, for
its app to say what it waits for. The dock's bar stays still over the pages: what it holds of each
(`DockStackPage`) follows the one value the pages move by (`DockStackHandle::moving`, a `PageMove`: where
it goes and how much of the other page is still covered), never on a clock of its own, so a gesture takes
it back too. The titles change places about halfway. The bar's back slides the page away as
the system's does. The root holds a page open (`Children::take_opened_docked`) until each child in it has
drawn its content (`Embedded::loading`) and its dock has joined.

Where nothing slides, a pane goes on showing what it did, over the tab that takes its place, until that
one is whole, or for `LOADING_GRACE` at most however many tabs go by (`leaving.rs`; `waited` is the wait
of both). So does a document whose first link puts it in a group with what it opened: it stays over the
group, strip and all. What stays is `inert`: it takes no press, has no keyboard and is not read, its
editor's layers too (`LayerInput::inert`), and so is what lies beneath, which may be drawn long before
all of it is whole: what is typed meanwhile reaches neither, and a tab given the keyboard takes it as
its page is seen (`State::keep_keyboard_from`). A tab picked from the switcher is given it so,
whatever had it before. What is seen though the state shows another, there or
beneath a page that slides, still counts as visible to the editors joined to the dock (`State::linger`),
which draw no other bodies. The panel of a gathered dock, a stacked page switched to without a slide,
and a `see_through` tab, behind which the new one would show, hold nothing: there the new one shows as
far as it is.

`DockState::documents_of` is what says which tab a tab or document is in, as the person knows it, that tab's
documents, and which of them it is, for the bar, the switchers and going back alike.
A swipe on the stacked bar's title goes to the document beside it in its tab (in the order of its panes,
then of their rows), and marks along the bar's bottom, the title's description too, say which of them is
shown. The page beside is built as the swipe starts, no sooner, and moves with the finger: also the first
after a start, to a document whose app has yet to start, has it whole within the slide
(`app-notes-on-a-phone` measures it). Until it is whole its cover names it, and says that it loads only once
it rests, as any page that slides in. Past the first the page gives a little and comes back. So it does past the last,
and asks for a document to add (`DockTab`'s `on_add`), where the document shown takes one. A
swipe that starts while the page still leaves ends that move and goes on from the next. 30 points of the
finger are enough to go there, however slow it is as it lifts, unless it comes back as far, fast. It closes
the on-screen keyboard, and is a switch: the page keeps the back it had.

The stacked bar's switcher (`DockSwitcherHandle`) lists the documents of the tab shown, with a row that asks for
one to add too, then the other tabs
in the order they were shown, each one card however many documents it holds, then what doesn't close and is
alone in its tab (the files) as rows. Before those rows come the tabs closed before that the code can open again,
each declared by a `DockClosedTab`; picking one asks its `on_open` (`DockHostEvent::Open`). The one held open by keys walks
tabs in the order they were shown, across panes and windows, like Alt+Tab;
`dock.switch.next`/`previous`/`cancel` are actions and the shell picks the keys. Escape always cancels
a switch, wherever the focus is: the overlay holds no focus, so the dock listens at the window.

## Windows and the window manager

Each surface lays its tree out over its rectangle; panes and splitters are canvas items at computed
rectangles, not nested boxes. A floating dock window is a beui `Window` (below) with resize grips in
a ring outside it, so content gets every press up to its edge.

- Where nothing opens windows, the dock moves and resizes the window's overlay itself.
- Where a host opens windows (`opens_windows`: space's panels, be-host's desktop), each dock window
  is a real window: its bar and grips call `begin_move`/`begin_resize` and the host moves it. The
  dock keeps each `Placed` report's `HostPlacement` and hands it back when the window reopens. A tab
  dropped where no window is (its carry's `outside`) floats into a new window at the pointer.

`DockState::windows` is bottom to top, the focused window is on top, and `Document::layers()`
follows. The dock's drop site offers each window's places relative to that window's node, topmost
window first; the board chooses only places in the window the `DragPoint` names.

The window manager (`beui-dock-host/src/unstyled/hosting/manager.rs`, `snap.rs`,
`beui-dock-state/src/hidden.rs`) is on `DockHostLayout` for any shell: the displays it is over
(`set_displays`, one `DockDisplay` each, with its number, its name and its screen; a dock given none
is one display), their `areas` (one `DockArea` per display: the whole screen, where a window goes
fullscreen, and the work area its docked bars leave, which a window is kept, snapped and maximized
in; a window belongs to the area it overlaps most, and its place
names that display), snapping, which follows the area as it changes, hiding and show-desktop
(a `DockWindow` declared `hidden` opens hidden and unfocused, until one of its tabs is shown;
the person and the content hide one only where its tab has `may_hide`, which a shell that lists
hidden windows gives its tabs, and the switcher lists them last and dim),
where a new window opens (`DockWindow`'s `opens`: `At` a place, or `Sized` or `Filling`, which go down
the one cascade, no larger than the work area, `Filling` ones and ones too wide for an upright area
filling it; `hosting/opening.rs`),
cycling a `DockTab`'s `group`, and `window_actions(disabled)`, which returns `dock.window.*` and
`dock.switch.*` actions with no keys, acting on the focused window. The root binds them
(projects/be3/guides/desktop/window_manager.md); the demo's Window manager page puts them in a menu.

The styled host draws a window, tiled or floating, as one design. A pane's title bar is its row of tabs, as
high as `title_row()` (it grows with larger text and for a finger), which is as wide as a sidebar of icons. The row holds the grip, the tabs, the
empty rest with the shown tab's menu at its end, and the close button, each a `Pane` of its own `Material`, a
hairline apart; a button is its whole piece. `use_window_chrome` is how much larger a window is than its page. A strip of more tabs than fit has no scroll bar:
it fades where it is cut, and ends in a menu of them all. The shown tab is one `Plate` with the body
it lies on (`DockPlateFace`), so a tab's content fills itself with no colour of its own. Panes are parted by a
seam of `SPLITTER_LINE`, held from `SPLITTER_REACH` past either side. Only a floating window
(`DockChromeHandle`'s and `DockBarHandle`'s `window`) has round corners, a close button red under the pointer,
and, where it is not glass, an outline (`Border::EDGE`); `DockPlateHandle::shape` says which edges of it a pane's body
lies along. The focused pane's shown tab has an accent line along its top and an icon in the accent, and nothing else says which pane
or window has the focus. Where the theme is `lined` (e-paper, where every material is white), a row ends in a
line but under its shown tab, a seam is a hairline, and a cut strip has an ellipsis instead of a fade.

`DockHost`'s `drag_modifier` makes the dock a window manager while those modifiers are held: a
primary drag anywhere in a floating window moves it, a secondary drag resizes it (or moves the
nearest split on a docked pane). Each window and pane claims those presses, so content never sees
them (`unstyled/modifier_drag.rs`; the root sets Super).

## Tabs that hold documents

A tab holds documents: one, which is then the tab, or several, in a group made by the person or by a
link followed (`Entry::Group`), whose panes each have a bar of their own under the bar the tab is in and split as
any do. There are two levels and no more: `DockState::normalize` lays a group inside such a group
into its bar, and turns one left with a single document back into it; a group alone in its pane
stays. A group is part of the one dock's tree, so a document moves in and out of it with its panel.
A document whose dock is joined is a pinned group (below), which counts as one document: a tab
dropped on its middle groups with it rather than entering its dock, and its own panes are part of it
and no level.

A tab that `opens_in` `Beside` a document (below) is a side pane of it while both are in one tab, and no document
there (`DockSpec::side_panes`, in the root's dock too): it gives the tab no name, icon or count, and a
phone's switcher neither lists nor counts it. Whoever declares it closes it with its document, and
back from it closes it, unless it was open beside the document before the dock showed one tab at a time
(`DockState::keep_side_panes`).

`DockState::documents` lists a tab's, `shown_document` is the one it shows or showed last, which its
title is made from ("Trip plan +2"; the person cannot name it) and which has the focus when the tab
is shown again (`show_entry`), and its icons are its first three documents'. Closing a tab closes
them all. The menu of a tab says "tab" for the tab (Add next tab to this tab, Close tab) and that of
one inside a tab "document" (Close document), and Separate documents makes each a tab. A tab the
code starts to declare is a tab of its own after the one its neighbour is in, unless its
`DockTab opens_in` names a document that is open: then it goes in that one's tab, after it
(`DockOpensIn::After`), as the workspace has the documents that links open, in a side pane at its
right (`Beside`), as it has a document's history, or over it (`Over`). It counts only as the tab is added.

**Pages over one another.** A tab that opens `Over` another is a page in the same document: the two lie in a group of
kind `DockGroupKind::Pages`, whose one bare pane runs from the bottom page to the top (`beui-dock-state/src/pages.rs`).
The page shown stands for all of them in every bar, count and switcher (`DockState::stands_for`), and Back shows the one
beneath (`DockState::back_from`): a stacked dock goes to the opener as from any page, a pane to the opener if that lies
in the same tab, beneath or not shown, else to the page beneath. The two differ after a link elsewhere opened the page.
The mode counts for the keys, the mouse's button and the system's Back alike. Pages gone back from stay in the state
(`left_pages`) and the host calls each one's `on_close` once, from the top, as soon as its tab is declared (after a restart it may come
later): the owner closes it, however late, and until then it is out of sight. An owner that may refuse, or asks the
person first, says so beforehand with `back_closes=false`: going back then makes the page a tab of its own beside, with
what was opened from it (`stand_beside`). One with no `on_close` stands beside too. Closing the tab closes every page, so it is closable only if all are. Nothing is dropped into the
group itself. A page laid over the one with the keyboard takes it, and Back returns it.
Back is a button of the pane's row, named after where it goes, the `dock.back` action (Alt+Left, which text and
programs keep for themselves, projects/be3/guides/beui_keyboard.md) and the mouse's back button over the pane.

The places above a page are the pages beneath it, or what its `DockTab path` says, each a `DockPathPlace`: a pick then
calls `on_path` with its index. In a row of tabs the shown one has them before its name, the last two by name and the others in a menu,
and the switcher starts with them. They take what the tabs leave of the row (`DockPathHandle::spare`), so they fold into the menu
from the first on, and are gone, before any tab gives up its name. A press on one never carries the tab. They are read only where one of
those shows. beui-demo's Dock pages page has both.

## Dragging, groups and locks

Dropping a tab on a tab bar inserts it where the bar parts for it (each bar is a `Reorder`), or, on
the middle half of a tab in the top row, puts it in that tab (`Reorder`'s `into`). On a page it has
two depths at each edge and a middle, each shown as the dock would be after the drop:

- The outer edge, `OUTER_EDGE` deep and held to `OUTER_EDGE_HELD` once reached: beside all tabs
  (`DockDrop::Split` of the pane), which parts the whole pane, its row too.
- The next `EDGE_ZONE` of the page: in this tab, beside its page, a split of the tab's pane there,
  or, where the tab holds one document so far, `DockDrop::Within`, which makes it hold two; only the
  page under the row parts (`parted_within`).
- The middle: in the tab the pane shows, in its row (`DockDrop::Group`; in a pane of a tab of
  several, after the document shown).

A tab of several goes beside all tabs or gives another tab all it holds, in one pane, but is never
split into one. A page with no places of its own for what is carried (the page of the carried tab
itself, a locked document) has only the first, `EDGE_ZONE` deep. Alt while dropping floats the tab.
Dragging a pane's grip carries the pane. Tabs and panes are carries on the drag
board (projects/be3/guides/beui/components.md, Drag and drop): a bar's row lifts its tab, the grip a
`DragSource`, and `DockTiles` is a drop site (`unstyled/fluid.rs`). At the lift, `State::spec`
offers every drop the state admits as a place (`DockPlace`), so a locked place is no place: those
above for each pane laid out now (`zones_in`), chosen in bands along its page's edges, each corner
split along its diagonal (`Zone::nearest_edge`), and in its middle, each zone leaving every
row of tabs to its bar: a pane holding others has a band for each page along its edge (`pages_of`),
under rows of any depth. So one place alone is under a point wherever the panes are at rest, and a
tab held still stays at it while they part. The splitters choose none and keep the place chosen last
(`Candidate::held_in`). A row of tabs is its bar's from end to end, and the bar's places lie where its tabs
rested (on the `ground` its `Reorder` is given), however they are shown since: a pane closing for the preview doesn't take the tab
carried over from under the pointer. Each place carries the `DockState` its drop leaves and where the carried
item rests in it. A surface's places are reached only where it is the topmost of the dock's surfaces
under the pointer and nothing but the dock's own layers covers it (`open_where`, `State::topmost`),
so a menu over the dock, a tool-bar band or another dock in the window takes no tab; a dock dialog,
modal or not, covers no place (`modal` blocks only its parent panel's input). Over no surface of the
home window, or one that offers no place (the window a lone tab is carried from), a `custom` place
floats the tab in a window of its own at the pointer, which moves that lone window; with Alt held
that is the only place. A window the host opens is not the home window: a lone tab carried inside
its own host-opened window has no place there and goes home, as the host moves such a window by its
bar. A carry's payload is a `DockCarry`, the dragged tab or pane with its dock's id, so another dock
in the document, whose tab ids may coincide, neither takes it nor hides a tab for it. Tool bars are
carries of the same board, with a drop site of their own (Dialogs, tool bars, fullscreen).

**From the keyboard.** A tab's row is a drag source whose tab button holds the focus, so a
focused tab moves with the carry keys (projects/be3/guides/beui_keyboard.md): Ctrl+Shift and an arrow move it
one place at once, along its bar, into the next bar or into the nearest of the dock's places
that way, and Move in the palette lifts it for the arrows to step between every place, each
said by its label ("beside all tabs, right of Files", "in this tab, right of Files", "with Files"),
until Enter drops it; Ctrl+Shift and an arrow pass over the places into a tab (`Stop::into`). A split answers only
the arrow its edge faces (`step_toward`), so Right reaches "right of" a pane, never its top
band. Carried off its bar, its row keeps the focus (hidden and shrunk, not collapsed); dropped
in another bar or pane, where its row is built again, the pane that shows it gives its panel
the keyboard (`keyboard_after_move`, which lasts for the drop's edit, or a carry), as pressing its tab
would. A pointer's drop always gives the dropped tab the keyboard (`drop_carried`), and a page put back
that had it as it was lifted has it again (`return_keyboard_after_carry`). Pane grips are not focusable, so a pane
moves only by the pointer.

**Splitters.** A splitter is a carry too (`SplitterCarry`), lifted at a mouse's or pen's press
(`DragSource::lifts_on_press`) and past the threshold along its axis by a finger, and the drop site of its own
carry alone: a `free` place over its tree's canvas, unbounded, which turns the pointer's travel from
the press into a `SplitSize` as `SplitSize::moved` does. Unlike a tab it previews by writing: each
place chosen is written with `State::edit` from its site's own effect, and a drop writes its place
too (not `drag_edit`, whose write runs after input, before the board hears the pointer, so it
would reach layout a frame late). Escape or a
cancelled press puts it back to the size it had at the lift. Its carry `reads_outside`,
so past the window's edge it follows the captured pointer to its clamp, and a release there drops
it there. It scrolls nothing. Its arrows step it `SPLIT_STEP` of the
space as before, and a keyboard carry (Move in the palette, Ctrl+Shift and an arrow) steps it the
same; Space stays unbound.

**The preview.** Nothing is written until the release. While a place is chosen (or a tab bar parts
for a tab from another pane, `part_for_bar`), each tree canvas lays its panes and splitters out
as the place's state would (`State::previewed`) and springs every rect from where it is drawn
(`Parting`, as `provide_settle` says): a pane that would close shrinks into its edge away from the
neighbour taking its room, and a pane that only the drop makes grows out of its edge. A pane's panel
keeps the size it has while the dock carries a tab or pane, and one that is uncovered then has that
of the page over it (`DockHeldSize`, `State::size_held`); in or over a tab of several panes it is
laid out for each place instead. It is clipped by the pane as it moves, and once dropped has the size it comes
to rest at, though the pane has yet to spring there (`Springing`). Its bars go with the edge they are at, laid
out once for the length they have where the pane comes to rest (`rest_growth`), carried or dropped, so they
are seen as the drop leaves them; what they cover of the panel is as it was until all is at rest: a
tab gliding home, a gap closing in a bar and a stacked page that slides count with the panes (`moving`). An
app whose screens only move meanwhile is not stepped for it (projects/be3/guides/apps/children.md, Under a
root). So no app or program in it lays out or draws a panel until the drop commits, and once then, and a bar once for
each place; a panel dropped into another pane moves there through its `Kept`, built once, and an app in it is
placed at its new size once, never unplaced on the way (a window resized mid-carry resizes its panels only
then too); its docked tool bars are the pane's and move with it. Nothing is said in words but to a screen
reader (`place_label`): what the drop would make is drawn from the state after it. `DockOpenings` draws each
pane only that state has where the canvas lays it out, and `DockJoined` the pane over a middle, over the page
there: the pane's row of tabs as it would be (`DockRowAfter`, the real faces, taking no input) over the
carried page itself (`DockPageAfter`), moved there through its `Kept`, at the size it has, clipped, over the
page's background. Its bars lie as they would after the drop. No tint covers it: the outline says where it
lands (projects/be3/decisions/a_carried_page_is_seen_where_it_would_land.md). A drop that would make a
floating window shows that window, following the pointer (`DockWindowAfter`), an overlay over the windows that
takes no input, as a carried bar has. An opening starts one point long (`SHUT`), so the page is never unplaced
between two places. A tab never opened has no page yet (`is_built`), as no app starts in a carry, and shows
its icon and name instead (`DockPreviewHandle::Unopened`). Where a page parts inside its tab, the document
there gets its row too (`State::kept_within`), and a tab that would hold one document more or fewer has its
title and icons as they would be (`State::becomes`). Openings lie over the panes, so over the editors placed
in them (projects/be3/guides/apps/children.md, Drawing order). The pane the page is carried from shows what
the drop leaves it, the next tab or nothing as it closes (`left_after`, `Page::After`), and a window left
empty is not drawn (`window_leaves`); with no place chosen it shows the page again. Of a tab of several
documents that joins another tab, which it does not survive, the document shown there is seen
(`State::lands`). The place is worked out again as the state changes under a carry held still
(`State::follow_place`). The carried tab is listed once: under the pointer while it floats or is over a bar,
else in the opening. Dropped, the panes go on from where they are drawn, those of a tab too, whose tree is
only then built (`Parting::go_on`). A group is a tab holding a dock tree of its own (`Entry::Group`); the tree
tidies itself after every change (a one-tab group becomes the tab). A pinned group is never tidied away and
admits only its own tabs, one that has a dock of its own joined in its place among them.

What an editor inside drags is a tab of the dock too, once the owner declares which (`DockLiftedTab`, by
the number it is dragged as): `DockHostLayout::carry_lifted` carries it (`DockDragged::Lifted`,
`unstyled/landing.rs`), with the places of rows of tabs, its middle on a tab among them, which puts it
in that tab, of an empty pane's middle and of each pane's outer edge, or each half's of a stacked dock,
not held past `OUTER_EDGE`, since what lies further in may take it itself. One the dock has moves as any
tab, and is carried out of its own row (`Reorder` knows its row by the payload). One it has not is asked
for (`on_open`) and its place stays drawn, with the title and icon it is declared with, until it is
declared as a tab, and lands there in that change with every document of its tab (`DockState::land`),
the pane it would have opened in showing on what it did, or until it is declared as neither.

A `locked` pane makes an area, which a pane split off it is in too. Locks belong to places, not
tabs: while an area is locked, what lies in it moves and splits freely inside but cannot leave or
float, and nothing from elsewhere comes in but a tab that opens, where a pane of the area stays
while empty (`keep`), though a pane may be split off beside it, no part of the area. Unlocked, a tab
lands where it is dropped, and is held there once that locks. The innermost locked part around a tab
decides (`DockState::lock_of`). What a tab belongs to is what declares it, wherever it lies: one
moved out of a joined dock closes with that dock, and one closed and declared again opens in the
pane it is declared in. A drop the state refuses (`DockState::admits`, `admits_leaf`) is no place:
nothing opens there, and a release there does nothing and the tab glides back to its bar; check
`admits` first when a drop test does nothing.

## Nested docks and the host seam

Every `Docking` declares through a `DockHostLink` (`beui-dock/src/link.rs`), plain data both ways:
`DockDeclaration` up, `DockHosted` and `DockHostEvent` down, `DockRequest` up, `DockBodies` for the
host to place. The link comes from the `DockJoin` of the tab body the `Docking` is built in, else the
`DockHostSlot` context above; with neither it panics. A `DockHost` provides a slot that draws the
dock in place; a platform's slot (`DockHostSlot::new`) hosts it elsewhere, which is how a dock in an
app reaches the host across the app protocol (be-sdk-api PROTOCOL.md, "Docks cross apps").

Of a floating window, `DockRequest::PlaceWindow` asks and `DockHosted::windows` reports one
`DockWindowPlace`: hidden, snapped to a part of a display, or at a rectangle from a display's
corner. `DockHosted::area` is what the dock's own docked bars leave, and `called` the tab a press
on what a modal dialog blocks called the user back to (`DockTabControl::attention`).

A `Docking` inside a `DockTab` of another joins it and draws nothing. Built in a `Kept`, the join
lets the tab go while that subtree is hidden (`kept_shown`) and takes it back,
with its declaration, once shown and the tab is free; a workspace keeps a live editor this way
under a revision's preview. Nesting happens in the
client: the outer dock splices the inner one in as a pinned group keyed `joined:<tab>`, so a host
only ever sees one declaration, and the inner `DockingLayout` goes through the outer dock. Each layer saves its own layout: the outer snapshot keeps only the hosting tab, so the
inner dock's owner saves the inner snapshot (be-sdk-beui does, through a `DockKeeper` in every
editor's frame; an owner that saves its dock itself provides `DockKeeper::none()`, as be-sdk-shell's
`Workspace::new` does). A `DockHost` hides any `DockJoin` around it, so a dock under it stands
alone even inside another dock's tab.

## Dialogs, tool bars, fullscreen

- **`DockDialog`**: a dialog hung from a tab (or another dialog), shown exactly while its parent tab
  is, never part of the `DockState` and never saved. It is a beui `Window` (below) owned by its
  parent's panel or dialog (`unstyled/dialog.rs`): beside its tab with a beak, or at the top
  centre of that panel when the tab shows no label (a bare pane). Dragged by its bar it stays
  where it is let go, kept a card's margin inside the window it shows in, until it closes.
  `modal` is the window's `blocks`: it blocks only the parent's panel and traps the focus. Where
  a host opens windows (the desktop, space) it is a window of its own over its tab's window,
  sized to its face, with no beak; its bar moves it through the host (`begin_move`), and a
  modal one still blocks its tab's panel and keeps the focus from it. In
  the stacked and gathered modes it is a sheet instead (the host's `dialog_sheet` face), and a
  sheet blocks the whole window whether or not the dialog is `modal`. Use it
  for content the dock must hold (a program's dialog, be-sdk-shell's `WindowDialog`); a form opened
  from a control inside a tab body is the shared `Dialog` (projects/be3/guides/beui/overlays.md), which finds
  its tab through `use_frame_anchor()`.
- **`DockBar`**: a tool bar belonging to a tab (or, with no `parent`, to the whole dock), drawn
  wholly by its owner, grip included (`DockBarGrip`). It shows only while its tab is shown, over an
  edge, docked in a band, or popped into a window of its own, whose place counts from the corner of the
  pane that shows its tab. Bars of two canvases are two bars, which follow one another only as each
  editor follows the layout kept for its block type (projects/be3/guides/apps/children.md). One with a `title`
  can be hidden, from its grip's menu and the frame's (Menus and pinned actions).
  A bar of the dock's own is on one display of the dock's (`set_displays`): the one its `display`
  names (its home), or the first with none, until it is dragged to another, whose name the layout
  keeps. While the display it was moved to is away it is on its home, and shows on none while that is
  away too, or is the first display, which has its own. Its owner hears where it is
  (`DockingLayout::bar_display`) and what the bars leave of each display (`area`), and declares a bar
  for every display it may be asked for. One declared for a display the layout knows no bars of starts
  out placed as the bar its `like` names, docked where that has a window (`DockState::adopt_bars`).
  A bar of a tab that hosts a joined dock (its dock's own bars, which the joined dock lends that
  tab, among them) lies around the whole of that dock (`DockGroupView`), outside the bars of the tabs
  in it, and goes nowhere inside it. Stacked, a page is all that shows of the docks around it, so
  their bars are around it too, outermost first (`DockState::hosts_of`). Bars of one tab on one edge
  lie in the order they were dropped, which is the order the layout holds them in.
  Dragged by its grip (`unstyled/bars.rs`), a bar is a carry on the drag board, lifted by the
  grip's `Interactive` (`DockBarControl::carry`; a finger on the grip drags the bar whichever way
  it goes, and one elsewhere on the bar scrolls it), and `Dock` is its drop site in every mode
  (`State::bar_spec`):
  `closest(band slots, sticky).when_far(float.thrown())`. Each band of what the bar may land on
  (its tab's page or joined dock, or any display for the dock's own) gives a slot at each gap of each run of bars and at its ends, read from the bars' laid-out
  rects, and is open within a bar of its edge (`DOCK_REACH`), held out to a bar and a half once
  reached (`DOCK_HOLD`); a bar grabbed floating over an edge reaches that edge's band only once
  pulled halfway from where it was grabbed towards it. The carried item is a square as long as
  the bar, centred on the pointer, so a band's slot is the one nearest along it (`following`)
  whichever way the bar lies. Away from every band it floats (`float_at`, a `custom` place): over
  the nearest edge of the one under it (shown while carried only within two bands of that
  edge), or, over none it may land on, in a window of its own (stacked there are no windows,
  so over the nearest edge of the tab shown); let go at speed there it is
  thrown along its path first, never into a band, and not at all with motion reduced. The bands
  draw the chosen place (`Lifting::preview`), the carried bar itself in it, laid out as it would be
  dropped there, and every bar slot glides (`Glide`) from where it was drawn as the place changes, so
  the bars beside it move aside. Only where no place is shown is the bar drawn under the pointer as
  grabbed (`Carry::drawn_by_site`, `DockBarLifted`), and it glides from there into the slot it comes
  to, carried or dropped. An app hears where its bar is shown meanwhile (`DockHosted::carried`), apart
  from the layout, which has it there only once dropped, and lays it out for that; the carry is `kept_in` the
  dock's window, so it crosses the dock's own windows and leaves the window it was popped into.
  Panels keep resizing while a bar is carried (`DockHeldSize` holds them only for tabs and
  panes). The grip's menu button holds the focus, so a focused grip carries its bar from the
  keyboard between the slots of every band ("the top band of Files"). An app's grip (a hosted
  `DockBarControl`) sends `DockRequest::MoveBar`, which the root dock relays onto the board as a
  `PointerId::Relayed` carry.
  A bar is as long as its content where there is room and scrolls along its length where there
  is not: bars at the two ends of an edge leave each other room, up to half of the edge, and one in
  the middle keeps clear of both. An app measures each bar it declares in unlimited room, which the
  root holds the bar's screen to, and lays it out in the screen it gets (be-sdk-beui's `docked.rs`).
- **The dock's own bands** (`DockEdgeBand`, `unstyled/reveal.rs`) are drawn in a layer of their own
  at `LayerLevel::Raised`, over room the dock leaves them, so its windows pass beneath them as they
  do beneath a floating bar.
- **Hidden bands**: a band of the dock's own bars along an edge the user
  auto-hid (by `DockBand`, a display and an edge; saved with the layout) takes no room and slides out
  from its edge by however far the owner says
  (`DockHostLayout::reveal`). Only a dock whose owner calls `offer_hidden_bands` (the root)
  shows Auto-hide in a dock bar's grip menu, and hides a display's bands while a fullscreen tab
  covers it. The owner hears each band's rect, whether it is covered and whether a
  bar holds it out (`hidden_bands`), and decides when to reveal it. A bar holds its band out while any
  overlay opened from inside it, other than an inert one, is open: the dock provides an
  `OverlaysWithin` (`beui-components-unstyled/src/presence.rs`) around each bar's content, so a menu, its
  grip's menu or a panel never has the band slide away from under it.
- **Fullscreen**: one tab at a time (`DockState::set_fullscreen`) moves its panel into an overlay,
  or a hosted `Window`, over an area; leaving puts it back without rebuilding. The dock binds no key
  to leave: whoever enters offers the way out, or the tab's `may_fullscreen` does.

## Test ids

A pane's bar is named after the pane's `id` (`dock.grip.<id>`, `dock.<id>.menu`,
`dock.<id>.pin.<action>`); a pane the user made, and the stacked bar, use the bare prefix `dock`. A
tab keyed by `TabId` or `u64` carries it (`dock.tab.<tab>.close`). `DockHost`'s `api`
(`DockApi::state`) hands a test the state.

## Windows and window hosts

A program has one `Document`, one reactive graph and one focus, but may show several top-level
windows. The code is `beui-core/src/window.rs` and `window/`; the component is
`beui::unstyled::Window` (`beui-components-unstyled/src/window.rs`), which shows through the base
`WindowLayer` (an `Overlay` a host may show as a window of its own). The mechanisms it uses are
beui-view's `window` module: `WindowHandle` and `use_window` (the window something is built in),
`opens_windows`, `placed_windows`, `clear_window`.

- **Output**: `FrameOutput::windows` holds a `WindowOutput` per window (`WindowId::MAIN` first)
  with its own layers, damage and pixels per point; what happens once per program stays on
  `FrameOutput`.
- **Requests and reports**: the program asks with `WindowRequest`s (`Open` with a `WindowRole`,
  `Resize`, `Raise`, `BeginMove`, `Place`, `Close`), and the host answers with `WindowReport`s
  (`Resized`, `Placed`, `Moved`, `Scaled`, `Rastered`, `Focused`, `Closed`) applied before the frame lays
  out. A `WindowPlacement::Host` is opaque to the program: store it from `Placed` and hand it back.
- **Hosting** (`Context::windows().window_hosting()`): `None`, every `Window` is an overlay in the main window;
  `Any`, a layer opens every window (space; `Context::windows().opens_windows()` is true only here); `Placed`,
  the platform opens only windows opened with a placement it handed out (an app's views), the rest
  are overlays inside their window. Hosting may change while running, and a `Window` follows. A
  platform with no main window of its own (an app's) calls `Context::windows().set_shows_main(false)`.

A `Window` is an `Overlay` with a window spec, so a program looks the same hosted or not. While it
is an overlay it may hang from an `owner` node (a reactive prop: an owner built after the window
is picked up) and point at an `anchor`: `WindowAnchor::Beside` a rect, placed `Placement::CARD`
with a beak from its `pointer` frame; `Node`, beside a node the same way, following it as it is
laid out; `Top`, the top centre of its owner, with no beak; or `Centre`, centred on its owner, or
on its window when it has none. With no anchor it sits at `at`, pinned to its owner so it moves
with it: a window the person moved keeps that `at`. `blocks` blocks its owner (no presses,
`scrim`, focus trapped); with no owner it blocks its whole window (`LayerPolicy::BlocksAll`).
`own_window=false` keeps it an overlay, sized to its content, even where windows are hosted.
A dock's dialog has a title bar and a solid body, as a window has, and is no panel of glass; its sheet on a phone is one.

A dialog's window of its own (one with an `anchor`, or that `blocks`):

- It opens `WindowPlacement::Over` the window its owner is in, where the anchor puts it (as
  `layer::resolve_rect` would place the overlay), and is placed again as the anchor moves; it
  draws no beak. Its anchor's rect, in the points of the window it is built in, is moved into the
  owner's window's points through where the host shows both (`window_origin`). It is kept inside
  that window unless what it hangs from is wholly outside it (an app's dialog hung from the
  host's tab).
- One that `blocks` covers its owner (with no owner, its whole window, never another window of
  its own) in the owner's window with an empty overlay that shuts out presses, asks it to close
  and draws the scrim. The rects a window reports (`overlay_rects`, `overlay_painted_rects`)
  leave out the windows of its own over it, so a host lifting the cover over other windows
  leaves the dialog its presses. The cover is laid out in the window it is shown in even while
  that window's node is out of the arena (`laying_out_window`); shown in a window its document
  holds no node for (an app's editor, whose region is a window of the document around it) it is
  shown in its document's main window.
- It opens at `WindowLevel::Normal` unless its `level` is above `LayerLevel::Normal`, which
  `Dialog` passes for a dialog about the whole session (the desktop's notices): then
  `WindowLevel::Above`, so programs' windows do not cover it.
- A `DockDialog` or `Dialog` asks for one (`own_window`) only where a host opens windows
  (`opens_windows()`) and not as a sheet; where it only places them (an app whose region has no
  windows) it stays an overlay, an anchored view.

`WindowHandle::begin_move`, `begin_resize` and `close` return false when the window is an overlay,
and then the caller moves it itself. What is built once and shown in one window after another (a
dock's panel, a docked tab's body) is given a `WindowHandle::following`, so its `use_window()` and
`pixels_per_point()` are those of the window showing it.

What a window's reports said is kept while it is closed, for the same id opened again, until
`forget_window`; a report that repeats it is dropped. A host that knows a window's size and scale
before it is built (an app's views) says so with `Context::windows().expect`, so its first frame
is laid out once.

Across windows:

- Each `Layer` names its window, and hit testing, claims and forwarding use
  `Document::window_layers(id)`, so a press never reaches another window's nodes at the same
  coordinates.
- Focus is one across windows. A host's `Focused { focused: false }` takes the focus out of that
  window and `true` gives it back; with nothing to give back, a dock window hands it to its shown
  tab (`window_focused` in `beui-dock-host/src/unstyled.rs`), else the document focuses the first
  focusable. Under `Placed` hosting, `Focused` moves the focus between windows instead.
- Key listeners at `KeyAt::Window` and actions are heard in the view of the window they are
  registered in (`Document::window_in_key_view`), so two app views each keep their own Escape and
  shortcuts, while an editor's page and tool bars, each a window of its own, share theirs.
- Damage, scroll copies, layout scale and raster are per window (projects/be3/guides/beui/text.md,
  "Layout scale and raster").
- Pointer input carries its window. A press held across into another window keeps dragging, its
  `PointerPress` naming the window under the pointer. Forwarding catchers (app regions, Wayland
  windows) get it in their own coordinates once the host has reported both windows' `Moved`.
- Dragging out of every window: a host sends `PointerLeft` while a button is held over no window;
  the drag board then drops nothing and calls the carry's `outside`, unless the carry
  `reads_outside` (a splitter). This happens only
  when the host opens every window; elsewhere a drag out drops at the last point inside.
- `be_lib_ui_types::Input` has no window: it is also the app protocol's input, and an app region is
  always one window.

**Testing.** `testing::Stepped::hosting_windows` (be-sdk-test's `DocumentTest::hosting_windows`)
runs a fake host that opens every window at its size and reports back the next frame: `frame_in`,
`take_window_requests`, `report_window`, `windows()` and `snapshot_window(name, id)`.
`Stepped::hosted` runs under a real window-hosting layer such as `beui_layer_space::Space`, as
be-host-wayland's space test does. Dock window-manager tests live in
`beui-dock-host/src/unstyled/tests/`.
