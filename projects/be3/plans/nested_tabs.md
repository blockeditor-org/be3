# Nested tabs

Depends on: none at the plan level; see each step.

A tab can hold several documents. On the desktop the top row is the tabs, and a tab with several documents has
a second row with them, and splits of its own. On a phone one document shows at a time under a bar that stays
still: a swipe on the bar goes through the tab's documents, and a tap on the title lists them and the other tabs.
Both are one layout, drawn by one dock.

The look was settled with the user in a mockup, private to them: https://claude.ai/artifact/DXgvaHnRBWuYkeo7ojc6tv
(the Nested proposal; the others there were turned down). Where it differs from this plan, follow the plan.

## Today

- The dock already nests: a tab dropped on a pane's middle makes a group with the tab shown there
  (`DockDrop::Group`, `Entry::Group`), with tab rows and splits of its own. Showing a tab reveals its group, and the
  saved tree holds it (a stack or split in a stack).
- `DockState::normalize` folds a group into its pane when the pane holds nothing else, so the only tab can't
  hold several documents. A group dropped into again nests without end. A group has no name in its row.
- The files' pane also holds Settings and History. Opening a block gives it a tab beside the one declared before it.
- A phone's bar belongs to the page and slides with it. The title is Rename (`Pin::Title`), and a count opens the
  open tabs. Back closes what it leaves.
- Quick open (Ctrl+P, be-root) scores every block the graph mirror holds on each letter, so it is slower the more is
  held and misses what is not. New and the editors' `pick_block` have a picker of their own (be-app-workspace).

## Rules

- **Two levels.** A tab holds documents, never another tab. A drop inside a tab adds to the pane it lands in. An
  editor's own panes (a joined dock, a pinned group) are part of its document and no level.
- **A tab is one while it holds one document**, with no second row. With several, every pane of it has a row. Its
  name is made from its documents, "Trip plan +2" with up to three icons, the one shown last first. A person can't name it.
- **Tabs are private to the person**, in the session's view state, as now.
- **A document is open once.** Opening it, by a link too, shows it where it is.
- **The app groups by itself only where a link is followed:** a document that is not open opens in the
  same tab, after the one it was opened from. One open in another tab stays there, and back returns.
- **A new document from the files is a tab of its own.** Ctrl-click, a drop, and Add put it in the tab shown.
- **One behaviour, no options.**

## The design

### What is shared

| Part | Shared | Only where it is narrow | Only where it is wide |
| --- | --- | --- | --- |
| The layout, its rules, saving | all | whether a tab's panes show together | sizes of splits |
| Going to a document, back, links | all | the page's slide | |
| The switcher, newest first | order, contents, actions | a sheet from the title | held Ctrl+Tab |
| The picker, Recent, the files | all | a sheet | a window at the top |
| Moving a document | the places and what they do | halves, and the row of marks | the two rows, windows |

`DockMode` chooses by the dock's own size, never by device, so a narrow window on a desktop is the phone. What only one of
the two needs (the last two columns) is kept in the same saved layout, as `DockCompact`'s sizes are, and read only in
its mode. Each device keeps its own session as now, and one opened on the other shows the same tabs.

### Outer splits and a tab's splits

The outer splits stay, so a chat can lie beside all tabs. Carrying a document over a page offers two depths on each side:

- **The outer edge**, 24 points deep and held to 48 once reached: beside all tabs. The preview moves the whole pane
  aside, its tab row too, and the opening is as high as both. It says "Beside all tabs".
- **The next 22% of the page:** inside this tab. The top row stays where it is, only the page under it parts, and it
  says "In this tab, beside Budget".
- **The middle:** in this tab, in that pane's row.

The same holds for a tab with one document, whose edges today only split the outer dock. In the rows, a drop on the
gap between two tabs puts it there; a drop on the middle half of a tab in the top row puts it in that tab. A tab with
several documents carried onto the middle of another gives it all of them, in one pane; its other places are the outer ones.
From the keyboard the places are the same, each said by the words above. All drops go through `DockPlace`, so what is
previewed is the state that is kept.

A phone does not lay out outer splits. Their tabs are listed among the other tabs, newest first, and are where they
were when the dock is wide again. Splitting on a phone always splits inside the tab.

### The phone

- **The order of a tab's documents** is its panes' order, then each row's. It is read from the tree, not kept.
- **The bar** is drawn once by the stacked dock, over the pages. A move is one value: the page left, the page
  gone to, which kind (opened, back, beside) and how far, 0 to 1. The pages and the bar both read it, so letting go
  midway takes both back. In the bar only what differs changes, in place: title, icon, the marks, back, the document's own buttons.
  The title crosses over in a short stretch about halfway, nudged 24 points the way the page goes.
- **A swipe on the bar's middle** goes to the next document. After the last comes Add, the picker. A vertical drag, or one on
  a button, is not a swipe. A second swipe during a move ends the first at once and starts from there.
- **The switcher** opens from the title: this tab's documents as cards with Add, then the other tabs, open ones and then
  closed ones, newest first. It replaces the count. Rename goes first in More.
- **Two at once.** Dropping a card on a half, or Put beside in More, splits the tab and shows its panes together: the
  two shown last, one above the other, or side by side when the window is wider than high. Each has its bar. Pulling
  the divider to an end shows one alone and leaves the split in the layout. Going to a tab from the files or the
  switcher shows one alone too.

Bars float over the page on every device, whether glass is painted or not (glass.md on branch
claude/sleepy-einstein-3g4v6x, being finished; its step 4 lays the bars out). So nothing here takes the page to
end where a bar begins: a page is as large as the window, is told its insets, and those don't change during a move.

### Back

The arrow shows only for what something opened: the files, a link, the profile menu, More. Who opened a page comes
from branch b/back-opens, and the page's slide from b/page-opens; this plan adds to them only that:

- Back inside a tab closes nothing. The document left stays in the tab, a swipe away.
- Back to the files puts the whole tab in Recent, as today closes a document.
- A document reached by a swipe or the switcher keeps the back it had.

### Recent

One list replaces `Recents` and `ClosedViews`: the 50 tabs shown last, each with its documents, their views and its
part of the layout tree. Closing a tab keeps it there whole, and opening it puts it back as it was. Open tabs come first.
A document taken out of a closed tab leaves it.

### The one picker

One component shows before anything is typed: Recent, the folder the document shown is in, all folders to browse, and New in
that folder. Typing searches names and folders together, with "In content" hits below, and each row says its path.
It is the workspace's picker view, which be-root places for Ctrl+P and editors place for `pick_block`, with the filter
they give. It replaces `PaletteMode::Blocks` and the picker's menu, More and Link pages. The files' search field shows the
same results in the files. The command palette stays, for commands.

**Finding a name among thousands.** Words of a query may match the block's name or a folder above it ("budget coast").
The mirror holds only what is shown, and the search index knows each block's own name but not its folders'. So the
stack keeps a table of names on the device: for each block the account may view, its name, type and parent, with the
names' words sorted.

- It is filled a page at a time from `Peer::changed_page` of each root and kept up from the same cursor, as the search
  index's catch-up is, but for viewers too. It says so while it is filling, and the mirror's names show meanwhile.
- A letter typed looks its word up by prefix, and narrows the last answer when the query only grew. The rarest word gives
  the candidates; the others are checked against each one's name and its folders. Nothing walks the table.
- The first 50 are answered, best first: whole names, then the starts of words, then folders; then what was shown
  lately. Renaming or moving a folder changes one row, since a path is read upward when a row is shown.
- Browsing asks for one folder's children (`BlockQuery`), as the files do.

### Files, Settings, History

- **Files** is alone in its pane, on the left on a desktop and under every page on a phone.
- **Settings** is a row in the profile menu, on both, and opens as an ordinary tab: a page of its own with a back arrow
  on a phone. The palette's Settings does the same.
- **History** is in a document's More, and opens beside the document in the same tab. There is one, and it follows
  the document it was asked for, moves to another's tab when asked there, and closes with its document. On a phone it is a
  page over the document, and back returns. It is not kept in the saved layout, so no start shows it.

## What makes it hard

- **Documents that stay alive.** A second `Docking` inside a tab would have a `KeepAlive` of its own, and a document
  moved between the two would be built again. So a tab with several documents is an `Entry::Group` of the one dock,
  whose `KeepAlive` is keyed by tab: any move is a change of the tree, and the panel, the app's instance, the caret and the
  scroll stay. A document with a joined dock moves as its pinned group, whole. *Trial, first in step 1:* a host test carries a
  text and a canvas through every place (own tab, in a tab, split, outer split, window) and finds the same
  instance, caret and zoom, and no app opened or closed.
- **Where a new tab goes.** A tab the shell starts to declare lands after the one declared before it, which may now
  lie in another tab's row. So a `DockTab` says where it opens: a tab of its own after the one shown, or in the tab of a named one.
  It counts only when the tab is new.
- **Joined chrome.** The workspace's dock is itself joined into the root's, so groups made by the person lie between two
  pinned ones. Bars name their pane by the hosting tabs on the way (`via`), and a group has none, so the paths
  hold; `lock_of` already looks through such a group. What must learn of it is what stands in for a tab: the stacked bar,
  the marks and the switcher ask for the tab at the top row and for the document, not only for `standing_in`.
- **Focus.** A tab goes back to the pane, and the document in it, that had the focus last. A move by swipe gives the keyboard to
  the page only once it rests, and closes the on-screen keyboard as the swipe starts. Turning back changes no focus.
- **Keys.** Ctrl+Tab held walks the tabs newest first, as the switcher does. Ctrl+PageDown and Ctrl+PageUp walk the
  documents of the focused pane's row. Where programs keep Ctrl+Tab, the first are the root's window keys, as now. Both work over an app's view, as
  the tab keys do today.
- **Saved layouts.** The tree can already say a group, so the dock's part needs no new node, and step 1 has only
  to show that one comes back. What is new beside it is whether a tab's panes show together (step 8) and Recent (step 7).
- **A neighbour that is not open yet.** A swipe shows a page whose app may not have started. b/page-opens says how such a
  page looks as it slides in. *Trial, in step 5:* time from the finger's first move to the neighbour's first whole
  picture, on the phone scenario. If it is over 250 ms cold, open the neighbours once the tab has been at rest for a second.

## Steps

Steps 1, 2, 4, 5 and 8 change the dock crates, as projects/be3/plans/a_shared_layout_tree.md step 2 does, and step 3
be-sdk-api: run each in turn with that plan's, never in parallel.

1. **Tabs that hold documents.** The two levels in `DockState`: a group stays while it has two documents, also alone
   in its pane; joining inside one adds to its row. Names and icons in the top row, the second row, where a new tab
   opens, and the keys. Done when: the trial above passes; state tests cover both levels, closing to one document, and
   reading a saved group back; paintings show a tab with one, two and five documents, and one with a split; a host
   test restarts with a grouped tab and finds it. projects/be3/guides/beui/docking.md describes it.
   Crates: beui-dock-state, beui-dock, beui-dock-host, be-sdk-shell, be-app-workspace, be-root-desk.
2. **Two depths of drop.** Outer edge and page edge, on tabs in the top row, and their words. Done when: tests drop at
   each place, on a tab with one and with several documents, by pointer and by keys, and find the state previewed; one
   finds the outer depth held to 48 points; paintings show both previews over the same page.
   Depends on: step 1.
   Crates: beui-dock-state, beui-dock-host.
3. **Settings and History out of the files' pane.** Done when: host tests open Settings from the profile menu at both
   sizes, and at a phone's go back to what was shown; History opens beside its document, follows it, moves and closes
   as above; a restart never shows it.
   Depends on: step 1, and b/back-opens landed.
   Crates: be-root, be-sdk-api, be-sdk-app-host, be-sdk-shell, be-app-workspace.
4. **The bar that stays.** Being built apart from this plan: b/page-opens slides the page under a still bar, for
   opening and back, b/back-opens says who opened a page, and b/bars-float lays the bar over the page with insets
   (glass.md's step 4). What is left here is what those did not make of "The phone" above: one value for a move that
   a swipe can drive too. Done when: a test steps a back gesture to a third, two thirds and back to none, and finds
   the bar's rectangle the same in every frame and its title and buttons as they were; paintings at 0, 0.4, 0.6 and 1
   of an opening and a back; reduced motion changes page and bar at once; `app-gestures` on a phone is no slower than
   before.
   Depends on: b/page-opens, b/back-opens and b/bars-float landed.
   Crates: beui-dock-host, beui-components-unstyled, beui-components-styled.
5. **Swiping and the switcher.** The swipe, the marks, the switcher from the title, and Rename in More. glass.md's bar
   loses its count. Done when: touch tests go through three documents with three swipes 30 ms apart, turn one back,
   and scroll a page and press each button without a swipe; the switcher's test finds this tab's documents, then the
   other open tabs newest first (closed ones come with step 7); the trial's times are written here.
   Depends on: steps 1 and 4.
   Crates: beui-dock-state, beui-dock-host, be-sdk-shell, be-app-workspace.
6. **Links open in the tab.** Done when: host tests follow a link to a document that is closed, on screen, and in
   another tab, at both sizes, and go back; the document left is still in the tab.
   Depends on: step 1, and b/back-opens landed.
   Crates: be-sdk-shell, be-app-workspace, beui-dock-state.
7. **Recent holds tabs.** Done when: a tab with a split closed and opened from Recent has the same documents, split,
   and scroll positions, also after a restart; back to the files on a phone puts it there; the files show Recent at
   the top at both sizes, and the switcher lists closed tabs after the open ones.
   projects/be3/guides/blocks/workspaces.md describes it.
   Depends on: steps 1 and 5.
   Crates: be-block, be-sdk-shell, be-app-workspace, be-app-file-tree.
8. **Two at once on a phone.** Done when: touch tests drop a card on each half, upright and on its side, move the
   divider, and pull it to each end; opened wide, the layout has the same split; the on-screen keyboard leaves the
   half being typed in visible.
   Depends on: step 5.
   Crates: beui-dock-state, beui-dock-host, be-sdk-beui.
9. **The table of names.** *Trial first:* fill it for 10,000 blocks from a server 30 ms away, and write here the time,
   the bytes sent and the size on disk. If filling takes over 30 s, or slows the first screen, keep the parent in each
   root's search index instead, and answer from there. Done when: a letter among 10,000 names is answered in 8 ms of
   CPU, and a test counts that the rows looked at grow with the matches, not the table; tests cover a word in a
   folder's name, a renamed and a moved folder, a deleted block, access lost, a viewer, and a restart offline.
   projects/be3/guides/blocks/host.md describes it.
   Depends on: none.
   Crates: be-host-stack, be-block-store, be-host-blocks, be-wasm-stack-api.
10. **The one picker.** Done when: Ctrl+P, Add, New and every `pick_block` show it; host tests at both sizes find one
    of a hundred blocks named Budget by its folder, browse to a folder, and make a document there;
    `PaletteMode::Blocks` and the pages it replaces are gone; `app-gestures` times it against the palette it replaces.
    Depends on: steps 7 and 9.
    Crates: be-app-workspace, be-app-file-tree, be-root, be-sdk-root, be-sdk-api, be-sdk-beui, be-sdk-shell.

Later, not part of this plan: opening a page or a folder with what is in it as one tab.
