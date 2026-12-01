# Folders without an editor, and a file tree for every block with children

Depends on: none.

The user's decision: a folder is only a container. It has no editor of its own (that landed:
guides/blocks/workspaces.md), and what the folder app showed (its layouts and sorting) moves into
the file tree, where every block with children gets it, not only folders.

## The file tree's display modes and sorting, for any block with children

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
