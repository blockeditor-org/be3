# Dragging in the file tree's icon views

Depends on: none.

The files' icon views (`crates/be-app-file-tree/src/root/icons.rs`, on beui's `TileGrid`)
open, select, rename, take pastes and give each tile its row's menu, but take no drags: a
tile is not carried, and a block carried in from elsewhere drops only on the tree's rows
(`arrival` in `root/ui.rs` reads the tree's `TreeApi::drag_over`, unset while icons show).

- `TileGrid` gains the tree's drag hooks (`on_drag_start`, a `drag_over` on its api answering
  into a tile or between two, and a reorder that parts the tiles where the container keeps an
  order), with the same names and shapes as `Tree`'s.
- The files use them as the tree's rows do: a tile carried onto a folder's tile moves it there,
  among its siblings reorders it (refused while the container is sorted), and a block carried
  in from a tab or a card drops onto a folder's tile.
- Done: a beui-host test of a tile carried between two others and onto a third, and a file tree
  test of each drop in large icons.
