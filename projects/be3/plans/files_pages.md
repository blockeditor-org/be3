# The files as pages, one design for every width

Depends on: none at the plan level; see each step.

## Goal

- The first page of the files lists Recent, Pinned and Places. A folder opens as a page of its own beside it, or over
  it where there is no room for both.
- There is one tree of components and one saved state for a phone, a tablet and a desktop. The space the dock has
  decides the layout, never the device. The main pointer decides how high rows are. A finger's press opens a panel as
  a sheet from the bottom, a mouse's as a popover or a centred dialog
  (projects/be3/decisions/beui_anchored_popups_sheet_on_finger_touch.md).
- Move, Rename and a block's menu are each one component, wherever they open from, as New and Search are
  (projects/be3/guides/apps/host_services.md, Picking a block).

Not part of it: moving a local account's files into an account on a server, and the contents of documents.

## Layout

The files are one tab that is never closed, a stack of pages: Home, then the folders gone into.

| Dock | Home | The pages above it |
|---|---|---|
| Narrow (stacked, as today) | the bottom page of the stack | over it, one at a time |
| Medium | behind a button at the start of the tab bar, laid over the page | in the files' tab |
| Wide | beside the tabs, as the sidebar | in the files' tab |

- On a medium or wide dock the files' tab shows "My files" while nothing is above Home. That is derived, not saved,
  so a dock that gets narrow again shows Home.
- Crossing a width only places the pages anew: the same pages, scroll places and selection, and none is built again.
- The sidebar is a part of the dock (a first page that stands beside), not a pane: it has no title bar, cannot be moved
  or closed, and its width is dragged and remembered. "No file open" goes, as the files' tab is always there.
- The files' tab can be moved among the panes as any tab.
- Back goes to the page beneath (Alt+Left, the mouse's button, a phone's Back and swipe). The path stands above the
  page's title, and no longer in the tab.

## Home

- Recent: what the shell keeps, a tab with two documents as one entry. Beside a tab bar it leaves out the open ones
  (projects/be3/decisions/a_tab_holds_documents_and_is_the_same_on_a_phone.md). Pictures of the blocks as cards on a
  narrow dock, rows in the sidebar. "See all" opens the list of the switcher.
- Pinned: the pins of every workspace, once each.
- Places: the workspaces, Unfiled, Shared with me, Recently deleted, the last three also when empty. In the sidebar
  they are a tree; on a narrow dock they are rows with their count, and a press opens the page.
- Recent and Pinned fold, which is remembered. A section with nothing in it is not listed.
- System is in the account's menu, under Settings. A guest sees Shared with me alone and no New. With more than one
  organization its name stands under "Files", and the account's menu switches.
- What waits to be sent, and being offline: a dot on the account's button, and the first row of its menu.
- A place or folder that can be added to has a plus. "Show only this in sidebar" in a folder's menu makes it the root of
  the tree, for this window, and "All files" takes it back.

## A folder's page

- Path, icon, name, the order, list or grid, More, and New, which names where it adds. On a narrow dock New and Search
  float at the bottom, and the page ends above them; elsewhere they are in the page's head and the sidebar.
- The list is flat: the sidebar is the tree. Orders: the block's own, name, kind, newest, largest. Sizes: compact or
  comfortable rows, small or large pictures. The first by the main pointer until picked.
- A tile and a row show the block's picture, else its thumbhash, else its icon; a folder shows the icons of its first
  children.
- An empty folder offers the kinds of New as tiles, where one may add. Loading, failed (with why, and trying again by
  itself), no access, nothing deleted: each says so in a line, and loading never looks empty.
- Unfiled says what made each block and where it is used, and has Move on each row.
- Row states: at most two marks, the rest in Inspect. Unread count, own access, read only, a link, a deleted link's
  target with Restore, one tag by its name and more as a count, sorted, an offer with Review, waiting for its key, no
  access, needs a newer app (with Update where there is one), damaged.

## Touch and selection

Hold selects, hold and move carries, on every size alike: it is the only way to order by finger. While something is
selected a bar says how many and has Move, Copy, Delete, More and close. More has Cut, Tags, Select all, and for one
block its whole menu, which is how a row without a button for its menu is reached by finger.

## Panels

- **Rename** on the page's title too, as in the tree and on a tab. A name too long says so and stays in the field,
  where today it is told of and the old one is back.
- **A block's menu** has Pin and Select after Share. The More of its page and a phone's File details have what the
  menu has under More too, from one description of it: now they have Rename, Move, Share and Delete alone.
- What the Rename panel did is told with Undo beside it, as what is renamed in place is.
- E-paper: nothing behind a panel is darkened, and kinds have no colour.

## Steps

1. **The dock's first page stands beside.** Layout above, with today's files as Home and today's folder pages above it.
   The saved state changes shape freely. Tests cross the widths with a page open, a selection and a scroll place.
2. **Home.** Unfiled, Shared with me and Recently Deleted are pages already, by the block of each
   (`be_block::FilesSection`): Places opens those. Depends on: step 1.
3. **A folder's page**, its states, and what becomes unused (the filter in the pane, which Search replaces, expandable
   rows in a page, the path in the tab). Depends on: step 1.
5. **The selection's bar, and what Panels says.** Depends on: step 3 (Pin: step 2).

The light theme, which kinds' colours were not made for, is looked at with each step: a kind's icon keeps 3:1.
Each step updates the decisions it changes (`file_tree_arrangements_live_in_the_view.md`: View is on the page itself)
and guides/blocks/workspaces.md, and has paintings at the three widths, light and e-paper.
