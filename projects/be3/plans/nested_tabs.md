# Nested tabs

Depends on: none at the plan level; see each step.

A tab can hold several documents. On the desktop the top row is the tabs, and a tab with several documents has
a second row with them, and splits of its own. On a phone one document shows at a time under a bar that stays
still: a swipe on the bar goes through the tab's documents, and a tap on the title lists them and the other tabs.
Both are one layout, drawn by one dock.

The look was settled with the user in a mockup, private to them: https://claude.ai/artifact/DXgvaHnRBWuYkeo7ojc6tv
(the Nested proposal; the others there were turned down). Where it differs from this plan, follow the plan.

## Today

- A tab holds one document or several, with a row and splits of its own (`Entry::Group`), at two levels and no more, also
  alone in its pane, named and drawn as below, and saved. Ctrl+Tab and Ctrl+PageDown go between tabs and documents.
  projects/be3/guides/beui/docking.md, Tabs that hold documents, describes it. A document a link opens goes in the tab of the one it was in.
- The files' pane also holds Settings and History. Opening a block from them gives it a tab beside the one declared before it.
- A phone's bar stays still over the pages. A swipe on its title goes through the tab's documents, and a tap lists them
  and the other open tabs. docking.md, Back and the switcher, describes it.
- Quick open (Ctrl+P, be-root) finds names in the table of names. New and the editors' `pick_block` have a picker of their own (be-app-workspace).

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

The outer splits stay, so a chat can lie beside all tabs; projects/be3/guides/beui/docking.md, "Dragging, groups and
locks", says where a carried document can land.

A phone does not lay out outer splits. Their tabs are listed among the other tabs, newest first, and are where they
were when the dock is wide again. Splitting on a phone always splits inside the tab.

### The phone

- **The order of a tab's documents** is its panes' order, then each row's. It is read from the tree, not kept.
- **A swipe past the last document** comes to Add, the picker (step 10), which the switcher has beside this tab's
  documents too. Until then the page resists there.
- **The switcher** lists closed tabs after the open ones, newest first (step 7).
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

- Back to the files closes the document it leaves with those that links brought into its tab from it, and step 7
  puts the whole tab in Recent.
- One open already that a link goes to has the
  link's document as its way back instead, and none once back went there.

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

**Finding a name among thousands.** The stack's table of names (projects/be3/guides/blocks/host.md, The table of names)
answers a name or a folder above it, "budget coast", among all the account may view, with its path. What is left for the
picker: `find-blocks` answers names only once the search index has answered too, so ask for them apart, to show at each
letter; answer also whether the table still lists a tree (`Names::filling`), and say so; and browsing asks for one folder's
children (`BlockQuery`), as the files do.

### Files, Settings, History

- **Files** is alone in its pane, on the left on a desktop and under every page on a phone.
- **Settings** is a row in the profile menu, on both, and opens as an ordinary tab: a page of its own with a back arrow
  on a phone. The palette's Settings does the same.
- **History** is in a document's More, and opens beside the document in the same tab. There is one, and it follows
  the document it was asked for, moves to another's tab when asked there, and closes with its document. On a phone it is a
  page over the document, and back returns. It is not kept in the saved layout, so no start shows it.

## What makes it hard

- **Joined chrome.** The workspace's dock is itself joined into the root's, so groups made by the person lie between two
  pinned ones.
- **Focus.** A tab goes back to the pane, and the document in it, that had the focus last.
- **Saved layouts.** What is new is whether a tab's panes show together (step 8) and Recent (step 7).
- **A neighbour that is not open yet.** A swipe shows a page whose app may not have started. b/page-opens says how such a
  page looks as it slides in. *Trial, in step 5:* time from the finger's first move to the neighbour's first whole
  picture, on the phone scenario. If it is over 250 ms cold, open the neighbours once the tab has been at rest for a second.

## Steps

Step 8 changes the dock crates, as projects/be3/plans/a_shared_layout_tree.md step 2 does, and step 3
be-sdk-api: run each in turn with that plan's, never in parallel.

3. **Settings and History out of the files' pane.** Done when: host tests open Settings from the profile menu at both
   sizes, and at a phone's go back to what was shown; History opens beside its document, follows it, moves and closes
   as above; a restart never shows it.
   Depends on: b/back-opens landed.
   Crates: be-root, be-sdk-api, be-sdk-app-host, be-sdk-shell, be-app-workspace.
7. **Recent holds tabs.** Done when: a tab with a split closed and opened from Recent has the same documents, split,
   and scroll positions, also after a restart; back to the files on a phone puts it there; the files show Recent at
   the top at both sizes, and the switcher lists closed tabs after the open ones.
   projects/be3/guides/blocks/workspaces.md describes it.
   Crates: be-block, be-sdk-shell, be-app-workspace, be-app-file-tree.
8. **Two at once on a phone.** Done when: touch tests drop a card on each half, upright and on its side, move the
   divider, and pull it to each end; opened wide, the layout has the same split; the on-screen keyboard leaves the
   half being typed in visible.
   Crates: beui-dock-state, beui-dock-host, be-sdk-beui.
10. **The one picker.** Done when: Ctrl+P, Add, New and every `pick_block` show it, Add from the switcher and by a swipe past the last document; host tests at both sizes find one
    of a hundred blocks named Budget by its folder, browse to a folder, and make a document there;
    `PaletteMode::Blocks` and the pages it replaces are gone; `app-gestures` times it against the palette it replaces.
    Depends on: step 7.
    Crates: be-app-workspace, be-app-file-tree, be-root, be-sdk-root, be-sdk-api, be-sdk-beui, be-sdk-shell.

Later, not part of this plan: opening a page or a folder with what is in it as one tab.
