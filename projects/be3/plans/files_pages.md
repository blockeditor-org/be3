# What the files and the settings go into is a page

What the files are zoomed into becomes a page the dock knows, with a bar, a Back and a tab like any other, on a phone
and on the desktop. Any block can be one: its page lists its children under the block's own icon and name, and is
another page than the block opened in its editor. A settings page opened from another lies over it the same way, in its
tab, instead of beside it. Any app can open such a page.

The dock has such pages (projects/be3/guides/beui/docking.md, Pages over one another), and undo is remembered by the
view that editors share. What is left is who opens them. All of this was found by reading; the line counts are
estimates.

## Design

### An app opens a page of its own

`OpenRequest` gets `page`: none opens a document, as today; `Over` lays a page over the page the request was made in;
`Tab` gives the page a tab of its own. That is all an app does to have pages, whatever it is written with. No list in
the shell or the manifest says who may.

- **Which page asked.** `ShowBlock::from` names a block, and Settings, Devices and Storage are one block in three
  editors, which can be open in two tabs besides. It names the shell's child (`ChildId`) instead, which the host knows.
  Then `tab_meant` no longer has to guess for a link.
- **Again.** `Over` looks for its page only among those of its own tab, and goes back to it if it lies beneath. So a
  folder can be open in the Files tab and in a tab of its own at once, and so can a settings page.
- **What lies beneath, asked for by name.** Opening a document that has pages over it goes back to it and closes them, as a
  pick in the path does: Settings in the root's menu leads to Settings, also while its tab shows Display. The same goes
  for whatever names the files. Picking the tab itself shows it as it was left.
- **From elsewhere.** What is in no tab of the shell (the root's menus, a side pane) has nothing to lie over: `Over`
  opens as `Tab` does.

### Which page it is

A page is a block and the editor that shows it (`TabItem::document`), and the request says that it is one. Today the
shell infers it (`TabItem::page(own && …)`), and only for a page of the asking editor's own block.

A container's page is the container in the files' editor, which names no `edits`, so `Workspace::editor_of` and the
host's `editor_app` would refuse it. A page's editor is taken as the request names it, by both: the app that asks knows
what its editor can show. Where none is named it is the block's own, as Display's is.

A page in an editor that edits the block's type, and isn't the one the block opens in by itself, is named after the
editor (Storage, Compare devices, Organization policies). Any other is named after its block.

Only a jump to a container (a link, quick open, a new workspace) needs the shell: the asker there is no files page. The
shell knows the files' tab already (`set_files_tab`) and which types are containers (`Press::Zoom`), so it opens the
container in that tab's editor. It also tells the path of pages in that editor, from the blocks' parents, so it follows
a move.

### What is kept

- `SavedLayout` keeps the pages with the dock's openers, as it does tabs. `Zoomed` goes.
- The pages of one tab share its view block, so a click on a folder makes no block. A tab of its own has its own view,
  as every document has. How a container is arranged and whether its row is open stay in it, an entry for each
  container (`ViewStateHandle::of`), which every page reads as it changes. So two pages lose nothing of each other's,
  though a write is held until nothing changed for a second, or for five at most. Any app with pages keeps what
  differs from page to page by its block likewise. The settings keep nothing in their view.
- A page gone back from is in neither Recent nor the closed tabs. A page's own tab is in both. A tab
  closed with pages over its first comes back with the first alone.
- Undo steps through what was done in any page of the tab, so after Back it still takes back what was done in the folder
  left: the host remembers it by the view the pages share, until its last editor closes, and so has the files' own list
  of acts (`History`) to be. The settings keep no such list: each page's undo is its block's, as today.

### What a page shows

The filter is the page's first row and scrolls away. New is a pinned action; the arrangement, Undo and Redo and the
container's menu are in More. Account is on the top page only. The tree is rooted at its container and watches nothing
outside it.

Sections that are no block (Recent, Unfiled, Shared with me) have no page: they fold in place, and Recent ends in a row
that says how many more there are and unfolds them in place. This changes what a tap on one does today.

- **Deleted, or no longer readable:** the page stays and says so, as any document's does (`DeletedBar`, with Restore,
  and `AccessDenied`). It doesn't leave by itself.
- **Moved:** the page stays, and its path changes.

### Getting there

- A link to a container, quick open and a new workspace open its page over what the Files tab shows. `Workspace::reveal`
  and its `revealed` focus go.
- A page is not reported as the focused block: that stays the document last shown, whose row is selected
  wherever a page of the files lists it.
- A middle click, Ctrl+Enter and Open in new tab open a page in a tab of its own (`Tab`), beside the documents, in the
  files and the settings alike. Ctrl+click goes on selecting several rows, as in every list that selects several.
- A row dragged out opens where the dock would put a tab, a document as well as a container. Today the dock's places
  take only its own tabs and panes.

### The settings

- **Over the page it was opened from:** every row, and every Open button, that leads to settings: Display, Input, Key
  remaps, Default editors, Tags, Prefixes, Home, Devices, Storage, the organization's policies, Offline, a profile, and
  the settings of a workspace or of a block above. Each says `Over`, and nothing else is written for it.
- **A document, as today:** a tag's block, the remapper's program, a pinned block.
- **The first page of a tab:** Settings from the root's menu and palette, and a folder's or a workspace's settings from
  its menu, as also Tags opened from the files. Nothing lies beneath it, so a pane shows no Back. On a phone, Back leads to what it was opened from, as from every
  document.
- **The list marks no row any more** as the page shown beside it: a page covers its list. `page_shown`, `kind_shown`,
  every `shown` handed down for them and `Focus::editor`, which nothing else reads, go with the two paintings. The rest
  of `each_setting_opens_as_a_page_beside_the_list` stays, renamed, and checks that each request says `Over`.
- **Going into a block in Storage** stays a zoom of the picture, with its own way up: it is one page.

### Keyboard and accessibility

- A page opened over the one that has the keyboard takes it, onto its first row. Back returns it to the row it left
  from, as the page beneath was kept. The dock does both for its panels; the files have to take the focus where they
  had it.

### Rejected

- **A list of the apps or editors that have pages**, in the shell or as `lists` in the manifest: the request says it,
  for any app.
- **The path from the blocks' parents for every page:** Devices is the block Settings is, and an organization's policies
  are in no block of the person's.
- **A second kind of back inside the files' tab** (today's `BackSlide` with `Zoom::above`): the dock's bar can't know of
  it, which is the fault this plan cures.
- **A dock of the files' own, joined in its tab:** its pages would be panes and tabs of that dock, so a folder could
  still not be a tab beside a document without a second way to open it.
- **A view block for each page:** each click on a folder would write one, and how a folder is arranged would be lost
  with it.

## Steps

2. **An app's own pages, and the files' first.** `page` in `OpenRequest` (`Over` and `Tab`), `from` as a child, a page's
   editor taken as named; the rooted tree, the shared view with its Undo, the filter as a row and the actions in the
   bar; middle click, Ctrl+Enter and Open in new tab. `zoom.rs`, `Location` and the files' `BackSlide` go. Done when:
   host tests at both sizes go into a folder and a canvas, back, up two levels by the path, and in from a link; one
   opens a folder in a tab of its own; one restarts with three pages open; one deletes, moves and hides the container
   shown; an app without beui opens a page over its own in a test; and opening the tenth folder deep costs no more frame
   time than the first, with what the ten hold in memory said. Depends on: none. Crates: be-sdk-api, be-sdk,
   be-sdk-shell, be-host-blocks, be-app-workspace, be-app-file-tree.
3. **The settings' pages.** The requests say `Over` or `Tab`, rows and buttons get Open in new tab, and the marks go.
   Nothing in the dock, the shell or the host changes but `Focus::editor` going. Done when: host tests at both sizes go
   Settings, Devices, a profile, back by Back and by the path; one opens Storage in a tab of its own; one opens a
   folder's settings from its menu and Tags over them; one opens a tag's block, as a document;
   one chooses Settings in the root's menu while Display lies over them.
   `on_a_phone_short_swipes_…` swipes between documents instead, and `a_settings_page_of_the_same_block_…` says what
   holds now. Depends on: step 2. Crates: be-app-settings, be-sdk-api, be-sdk, be-sdk-shell, be-host-tests.
4. **Carrying between two pages of the files.** What is carried in from another files page lands only on a row that is a
   folder today: it also lands on the page itself and among its rows, as the page's own rows do. Done when: a host test
   moves a file between two folders side by side by dropping it on the other's page. Depends on: step 2. Crates:
   be-app-file-tree.
5. **A row dragged out to a tab.** The dock offers its places to a carry its owner says it can open. Done when: a host
   test drops a folder and a document at a pane's edge and into its row. Depends on: step 4. Crates: beui-dock-host,
   be-sdk-api, be-sdk-beui-dock, be-sdk-root, be-sdk-shell, be-app-file-tree.

About 500 lines go: `zoom.rs` (200), `Location` and its parts (110), the slide and the zooming half of `reveal` in
`ui.rs` (70), `revealed` in the shell (40), and the marks in the settings (80).
