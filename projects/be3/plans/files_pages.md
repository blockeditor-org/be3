# In the files, a container is a page

What the files are zoomed into becomes a page the dock knows, with a bar, a Back and a tab like any other, on a phone
and on the desktop. Any block can be one: its page lists its children under the block's own icon and name, and is
another page than the block opened in its editor.

All of this was found by reading; the line counts are estimates.

## Design

### A tab's pages lie over one another

`DockOpensIn` gets a third way beside `After` and `Beside`: `Over(page)`. A tab opened so takes the place of `page` in its
tab. The page beneath stays declared, and no bar, count or switcher lists it, as they leave out a side pane. So one
state serves both sizes:

- **Stacked**, a page over another slides in and out as every page does, by its opener.
- **Tiled**, the pane shows the topmost page, and the tab has its name and icon.

**Back.** A stacked dock goes to the opener. A pane goes to the opener if that is a page of the same tab, else to the page
beneath. They differ only after a jump: a folder opened from a link in a chat goes back to the chat on a phone, while on
the desktop, where the chat still shows beside it, the Files tab goes back to the folder it had. Either way the page left
closes (`stays_going_back` leaves it open today for two documents of one tab, but for a side pane; a page over another is
the second exception).

**The path.** A page may tell the dock the places above it, each a name, an icon and an answer to a pick
(`DockTab path`). A roomy bar shows them before the name, the title's switcher starts with them. Picking one that lies
beneath goes back to it and closes those over it; another opens over the page shown, and Back returns from it. The
shell makes the path from the blocks' parents, so it follows a move.

The dock and its protocol learn `Over` and `path`, and nothing of files or blocks.

### Which page it is

A document is a block and, for a page of it, an editor (`TabItem::document`), so a container's page is the container in
the files' editor. That editor names no `edits`, so `Workspace::editor_of` would refuse it: the manifest says that an
editor `lists` any block's children, which the shell goes by. Such a page is named after its block; a page in an editor
that edits the block (the settings' storage) stays named after the editor.

A click looks for a container only among the pages of its own tab. So a folder can be open in the Files tab and in a tab
of its own at once.

### What is kept

- `SavedLayout` keeps the pages with the dock's openers, as it does tabs. `Zoomed` goes.
- The pages of one tab share its view block, so a click on a folder makes no block. A tab of its own has its own view,
  as every document has. `Arranged` and `Opened` stay in it, by container. `ViewStateHandle::keep` reads once and then
  writes all it holds, so two pages would overwrite each other: both kinds are read as they change, and written by
  changing one entry of what is there.
- A page gone back from is in neither Recent nor the closed tabs. A container's own tab is in both.
- Undo steps through what was done in any page of the tab, so after Back it still takes back what was done in the folder
  left. The host takes back only changes the asking editor made, and only while it is open (`step_changes`), so it has to
  remember them by the view the pages share.

### What a page shows

The filter is the page's first row and scrolls away. New is a pinned action; the arrangement, Undo and Redo and the
container's menu are in More. Account is on the top page only. The tree is rooted at its container and watches nothing
outside it.

Sections that are no block (Recent, Unfiled, Shared with me) have no page: they fold in place, and Recent ends in a row
that shows the rest. This changes what a tap on one does today.

- **Deleted, or no longer readable:** the page stays and says so, as any document's does (`DeletedBar`, with Restore, and
  `AccessDenied`). It doesn't leave by itself.
- **Moved:** the page stays, and its path changes.

### Getting there

- A link to a container, quick open and a new workspace open its page over what the Files tab shows. `Workspace::reveal` and
  its `revealed` focus go.
- A page of the files is not reported as the focused block: that stays the document last shown, whose row is selected
  wherever a page lists it.
- A middle click, Ctrl+Enter and Open in new tab open a container in a tab of its own, beside the documents. The request
  has to say so (`OpenRequest`), as it names no place today. Ctrl+click goes on selecting several rows, as in every list
  that selects several.
- A row dragged out opens where the dock would put a tab, a document as well as a container. Today the dock's places
  take only its own tabs and panes.

### Keyboard and accessibility

- Back is one action of the dock, for the pane that has the focus: Alt+Left and the mouse's back button, after the
  focused control had its turn. Neither does anything in the dock today.
- A page opened over the one that has the keyboard takes it, onto its first row. Back returns it to the row it left from,
  as the page beneath was kept.
- The path is a list named Location, and the page's name is its heading. Back is named after where it goes.

### Rejected

- **A second kind of back inside the files' tab** (today's `BackSlide` with `Zoom::above`): the dock's bar can't know of it, which
  is the fault this plan cures.
- **A dock of the files' own, joined in its tab:** its pages would be panes and tabs of that dock, so a folder could still not
  be a tab beside a document without a second way to open it.
- **A view block for each page:** each click on a folder would write one, and how a folder is arranged would be lost with it.

## Steps

1. **Pages over one another in the dock.** `Over` and `path` in the state, the snapshot, the protocol and the bars; Back in a pane's
   title row, with its key and button. beui-demo has a page of it. Done when: state tests of Back in both modes after a
   click, a jump and a pick in the path, across a change of size and a restore; paintings of both bars, roomy and narrow.
   Depends on: none. Crates: beui-dock-state, beui-dock-host, beui-dock, be-sdk-api, be-sdk-beui-dock, be-sdk-root, beui-demo.
2. **A container's page.** The manifest's `lists`, the shell's pages, the rooted tree, the shared view with its Undo, the filter as a
   row and the actions in the bar. `zoom.rs`, `Location` and the files' `BackSlide` go. Done when: host tests at both sizes go into a
   folder and a canvas, back, up two levels by the path, and in from a link; one restarts with three pages open; one
   deletes, moves and hides the container shown; and opening the tenth folder deep costs no more frame time than the
   first. Depends on: step 1. Crates: be-sdk-manifest, be-sdk-descriptors, be-sdk-shell, be-app-workspace,
   be-app-file-tree, be-sdk-api, be-host-blocks.
3. **A container in a tab of its own.** Middle click, Ctrl+Enter and Open in new tab. What is carried in from another files
   page lands only on a row that is a folder today: it also lands on the page itself and among its rows, as the page's own
   rows do. Done when: a host test moves a file between two folders side by side by dropping it on the other's page. Depends on: step 2. Crates: be-sdk-api, be-sdk-shell,
   be-app-file-tree.
4. **A row dragged out to a tab.** The dock offers its places to a carry its owner says it can open. Done when: a host test
   drops a folder and a document at a pane's edge and into its row. Depends on: step 3. Crates: beui-dock-host,
   be-sdk-api, be-sdk-beui-dock, be-sdk-root, be-sdk-shell, be-app-file-tree.

About 420 lines go: `zoom.rs` (200), `Location` and its parts (110), the slide and the zooming half of `reveal` in
`ui.rs` (70), and `revealed` in the shell (40). About 600 come, over half of them in the dock for any app's use, so the code grows.
