# The files as pages, one design for every width

Depends on: none at the plan level; see each step.

## Goal

- The first page of the files lists Recent, Pinned and Places. A folder opens as a page of its own beside it, or over
  it where there is no room for both.
- There is one tree of components and one saved state for a phone, a tablet and a desktop. The space the dock has
  decides the layout, never the device. The main pointer decides how high rows are. A finger's press opens a panel as
  a sheet from the bottom, a mouse's as a popover or a centred dialog
  (projects/be3/decisions/beui_anchored_popups_sheet_on_finger_touch.md).
- New, Search, Move, Rename and a block's menu are each one component, wherever they open from.
- The first launch goes from a welcome page to an empty "My files" without passing a page of accounts or organizations.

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

- **New** names where it adds. A name (optional), a grid of the common kinds and Import a file, then "More kinds" with
  all of them and a field to find one, games and test kinds grouped. The kinds an update loses carry a small warning
  triangle, whose name for a screen reader and tooltip say so, and no heading of their own: the light warning here, the
  strong one, the bar over the document, once it is open. A document opens once made; a folder has its name selected.
- **Search** (Ctrl+K, the field in the sidebar, the round button on a narrow dock) finds names, then contents below
  them, never above. A row of filters: everything, then the kinds the person has. Typing also offers up to three kinds
  whose name has a word starting so, and `New "…"`, which opens New with the name. It replaces the files' own filter
  and the picker.
- **As a picker** for an app it lists only what the app takes. Where the app takes something new, it makes and imports
  it in place, with kinds and templates, as today.
- **Move** lists every place one may add to as a tree, says where the blocks are now, makes a folder there, and names
  its place on the button. Where the place is seen by people the blocks are not, the button says how many gain access;
  offline it says it can't tell. Dragging says the same beside the pointer.
- **Rename**: in place in the tree, on the page's title and on a tab (F2, a double-click); from a menu on a narrow dock
  as a panel with the name, every icon, and any colour. Enter or a press elsewhere saves, Escape doesn't, an empty name
  keeps the old one, one too long says so and stays.
- **A block's menu**: Rename, Move and Share at its head, then Pin, Icon and color, Open in new tab, Select, More,
  Delete. More holds everything else today's menu has. What can never apply is left out, what can't be done now is
  disabled and says why. My files has no Move or Delete, a workspace one was added to has Leave, a link Remove link.
- Move, delete and rename say what they did with Undo beside it, and Undo stays in a folder's bar on a phone.
- E-paper: nothing behind a panel is darkened, and kinds have no colour.

## First launch

1. Welcome: use on this device, sign in or create an account, open a link. It shows while there is no account; with
   several, the list of accounts stays. In a browser the first says in a line that the files stay
   in it and that clearing the site's data deletes them. No name is asked for a local account.
   Making a local account there is what asks the browser to keep the site's data, and nothing else does by itself:
   what an account on a server has comes back from it. For such an account a row in Settings, shown in a browser alone,
   asks for it, and says whether the browser agreed.
2. The gateway's token, only for a server that asks for one, the default one too, before the sign-in.
3. Sign in: the short address and the code, each with Copy, a QR code of the whole link except on a narrow dock, Open
   browser, Use another server. It polls and goes on by itself, and checks as the app is returned to. Denied, ended
   and refused say so and offer to start again.
4. The page after it names the account's email, as a stranger could approve the code with an account of theirs.
5. A new account: its recovery words, which can be selected and copied, then three of them asked for, naming a wrong
   one. An account with a key: another device's code, asked for by a button, or the words.
6. "My files", empty. The account's only organization opens by itself.

An invite, a share link and a contact link are all taken by "Open a link"; the server comes from the link, and one that
needs an account leads to signing in and is opened after it. Sharing on a local account says that it needs an account.
The portal's warnings and its fresh sign-in stay.

## Steps

1. **The dock's first page stands beside.** Layout above, with today's files as Home and today's folder pages above it.
   The saved state changes shape freely. Tests cross the widths with a page open, a selection and a scroll place.
2. **Home.** Depends on: step 1.
3. **A folder's page**, its states, and what becomes unused (the filter in the pane, expandable rows in a page, the path
   in the tab). Depends on: step 1.
4. **New and Search**, with the picker's uses. Depends on: step 2.
5. **Move, Rename, the block's menu, the selection's bar, Undo in toasts.** Depends on: step 3.
6. **First launch.** Depends on: none until its last page.

The light theme, which kinds' colours were not made for, is looked at with each step: a kind's icon keeps 3:1.
Each step updates the decisions it changes (`file_tree_arrangements_live_in_the_view.md`: View is on the page itself)
and guides/blocks/workspaces.md, and has paintings at the three widths, light and e-paper.
