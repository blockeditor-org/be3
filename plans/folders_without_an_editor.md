# Folders without an editor, and a file tree for every block with children

Depends on: none.

The user's decision: a folder is only a container. It has no editor of its own, and what the
folder app (`crates/be-app-workspace-index`, "Folder") showed moves into the file tree, where
every block with children gets it, not only folders.

## 1. Delete the folder app

The folder app holds editors only (`folder` and `workspace`, each `edits` a type). The folder,
workspace, view and file block types, with their children rules (`add`, `delete`, `replace`,
`reorder`), are declared by be-app-workspace (workspace-ui) and built by `crates/be-type-workspace`,
and stay. Before the app goes, check that the file tree already does what its editor did for a
person, and add what it lacks there: dropping files and blocks onto a folder
(`be-app-workspace-index/src/root/drop.rs`), renaming an entry in place from its row menu, and
adding and reordering entries.

- Delete `crates/be-app-workspace-index` (its `folder` and `workspace` editors) and every place
  that stages, names or tests it: BUCK and apps.bzl lists, the dev workspace's apps, host tests,
  be-root and workspace-ui code that asks for it, and the guides that name it
  (guides/blocks/workspaces.md, guides/apps/host_services.md).
- A folder (and a workspace block) has no editor. Opening one directly shows it in the debug
  editor (`crates/be-app-example-block-debug`) and nowhere else; the files pane, quick open and
  a press on a folder card expand or reveal it in the tree rather than opening a tab.
- Creating a folder opens nothing: it is made where it was asked for (the files pane, a picker
  pick, the location page) and shown selected in the tree. The picker stops offering a folder
  as a template that opens.
- Done: no first-party code names be3.workspace-index; host tests that opened a folder in its
  own editor either reveal it in the tree or are deleted with a reason; a test shows that
  creating a folder adds it to the tree, selected, with no new tab or editor.

## 2. The file tree's display modes and sorting, for any block with children

The file tree (`crates/be-app-file-tree`) lists any block's children, so these work for a
folder, a workspace, a text block's children, a presentation's slides, and so on.

- **Display mode**, per listed container and remembered in its view state: a tree (the
  default), small icons, and large icons (a grid of cards, each with the block's icon or its
  preview). Switching keeps the selection and the keyboard focus.
- **Sort**: by default the block's own order, which can be reordered by dragging where the
  container allows it (`children.reorder`). Other sort modes (name, kind, last changed,
  created) show a sorted view without changing the block's order; dragging to reorder is off
  while one is chosen, and choosing the block's order brings it back.
- The controls live in the file tree's tool bar and its menu, with icons from
  `beui_core::icons`, and follow the keyboard conventions (guides/beui_keyboard.md).
- Done: paintings of each display mode and of a sorted listing, a test that a sort mode leaves
  the block's stored order unchanged, a test that a text block's children list and sort like a
  folder's, and beui-demo or the gallery showing the icon views if they add new components.
