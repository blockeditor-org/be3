# How the files list a block's children is kept in the files' view, per container

The page of any block with children (a folder, a workspace, a text block, a
presentation) lists them as compact or comfortable rows, or as tiles with a small or a large picture, in
the block's own order (the default, which dragging changes) or sorted by name, kind, when each was made or size. Each
container's choice is kept in the file tree's view state (`Arrangement` in
`projects/be3/crates/be-app-file-tree/src/root/arrange.rs`), an entry for each container a
choice was made for.

- **Per container, in the view.** It is how this place looks at that container, as which
  folders are open (`Opened`) is: two sessions, or a phone
  and a desktop, keep their own, and nobody else's files change when one person sorts.
- **A page's list is flat, and a display shows only on it.** The sidebar is the tree: it lists many
  containers at once and nests them, and a grid nested in a tree row would be neither. Rows that unfold
  in the page too would be a second place to see the same. Sorting applies wherever the container's
  children are listed, in the tree or on its page.
- **It is picked on the page itself**: the order, by its name, and rows or tiles are buttons beside the
  page's title, and the sizes lie in the menu of the order. In a row's menu it would change, and mark
  the choice of, a page the person isn't looking at.
- **Until a person picks a size, the main pointer does**: compact rows for a mouse, comfortable ones for
  a finger, and the menu marks the one shown. Once picked it stays, whatever points at it.
- **The rows of the sidebar's tree are all one size**, whatever was picked for the containers in it.
- **A sort is a view, never an edit.** The block's stored order stays as it was, and while a
  container is sorted nothing is dropped among its children (a row can still be dropped onto
  it); choosing Block order brings reordering back.
- **Each sort has one direction**, the one a person wants first: names A to Z, kinds A to Z,
  newest first, largest first. No ascending/descending toggle.

## Rejected

- **In the container's own content or metadata**, as the old folder app's layout was meant to
  be: one person's sort would reorder everyone's view of a shared folder, and a block that is
  not a folder has no place for it.
- **In user settings** (projects/be3/guides/settings.md): a setting is the same everywhere for the person,
  while how a folder is looked at belongs to the place it is looked at from, like the rest of
  a session's view state.
- **A fifth display, "Automatic"**: it would show the same as one of the others, and a person who picks
  one has no reason to go back.
- **One display for every page**: a photo folder wants large pictures while its parent stays rows.
