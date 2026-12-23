# beui collections: one model, interchangeable arrangements

Depends on: none at the plan level; see each step. It is written as parts
(projects/be3/decisions/beui_unstyled_is_styled_by_composing_parts.md) and replaces the trees, tile grids and
list boxes projects/be3/plans/beui_unstyled_parts.md leaves out.

The files pane switches between a tree and small or large icons (`Display` in
`projects/be3/crates/be-app-file-tree/src/root/arrange.rs`), as a file manager switches between list and icon
views of one folder. In beui those are two components, `unstyled::Tree` and
`unstyled::TileGrid`, each with its own state, and the app glues them together.

## What they share and where they differ

Both are on the same roving focus (`Roving`, `CompositeEntry`, `ItemMenus`), one Tab stop with
arrow keys inside.

**The same:**
- items: `keys`, plus an `item` function (`TreeItem` or `TileItem`);
- selection: `selected`, `on_select`, `on_open`;
- the clipboard: `pastes`, `on_paste`;
- row menus;
- dragging, whole (`row_drops.rs` in beui-components-unstyled): `drag` (`RowDrag`), the `Carry` an
  item lifts onto the drag board, if any, and `drops` (a `RowDrops` for each type of payload
  taken), which says where one may go and puts it there. Both parts make the collection one drop
  site (`DropRows`), part the items for a place among them, mark the item a drop goes into (the
  handle's `landing`), and have one drop type, `RowDrop::{Into(key), Among { parent, after }}`.

**Different:**

| | `Tree` | `TileGrid` |
|---|---|---|
| rename | `editing`, `on_edit`, `on_rename`, `on_cancel_edit`, with its own field | `on_edit` only |
| typeahead | yes | no |
| the parent of a drop among the items | the row whose children they are, `None` at the top level | always `None`: it does not know whose children it shows |
| hierarchy | depth, expansion, `ancestors`, reveal | one container's children |
| arrow keys | a column, with left and right to collapse and expand | two dimensions |

**What the app writes to cover the difference:**
- **The grid's parent.** `row_drops` in `be-app-file-tree/src/root/ui.rs` makes the `drops` of
  both (the pane's own rows, and blocks carried in from elsewhere), and takes a `container`, the
  one zoomed into, which it puts in place of a `None` parent for the grid (`icons.rs`).
- **Rename in the grid.** `be-app-file-tree/src/root/icons.rs` builds its own rename field for
  tiles: Escape cancels, Enter submits, leaving finishes, select all on focus.
- **Tile sizes** are pixel consts in the app (`Shape` in `icons.rs`).

## The shape

```rust
<Collection keys item selected editing pastes menu on_select on_open on_rename drag drops …>
  <CollectionTree ancestors on_expand>{|row| …}</CollectionTree>     // or
  <CollectionGrid>{|tile| …}</CollectionGrid>                        // or
  <CollectionList>{|row| …}</CollectionList>
</Collection>
```

- **The root owns everything that does not depend on layout:**
  - keys and items (a label and a description, plus what an arrangement asks for);
  - selection, single and multiple (a file manager needs multiple; neither has it today);
  - rename, with its field, as `Tree` does today;
  - pastes and row menus;
  - typeahead and opening;
  - scrolling to and revealing the focused item (wired in styled's tree face today);
  - dragging: `drag` and `drops` as they are, over `DropRows`, which an arrangement gives what
    depends on layout (the way items are split, the places at each one's ends, the item a gap
    goes before). A grid is told its container, and gives it as the parent of every
    `RowDrop::Among`.
- **An arrangement part owns layout and arrow keys only:**
  - `CollectionTree`: depth, expansion, ancestors, reveal, arrow keys in a column with left and
    right to collapse and expand;
  - `CollectionGrid`: tiles in rows, arrow keys in two dimensions;
  - `CollectionList`: a flat column, arrow keys up and down. It is the one selection model for
    flat lists: styled's selectable `ItemList` (projects/be3/plans/beui_styled_semantic.md step 5) is a
    `Collection` in this arrangement, and `unstyled::ListRow` and its roving list go.
- **An item part hands its face one handle:** selected, focused, editing, drop target, carried.
  A row face and a tile face draw from the same handle.
- **Switching arrangement swaps only the part.** Selection, a rename in progress and the drag
  state live in the root and survive it.

## Done means

- `unstyled::Tree`, `unstyled::TileGrid` and `unstyled::ListRow` are gone; `Collection`, its
  arrangements and the item part replace them. Styled has a tree face, an icon face with tile
  sizes from tokens, and a row face, and beui-demo has a page switching one collection between
  tree and icons, with paintings.
- The files pane uses one `Collection` with its display choosing the arrangement. `row_drops`'
  `container` and its own rename field (`icons.rs`) are deleted, and typeahead works in the icon
  views.
- Multiple selection works in every arrangement: shift and control (command) clicks, shift with
  the arrows, and dragging several items.
- The files pane's host tests and the drop tests keep passing; the large-icon tiles' thumbnails
  (projects/be3/guides/blocks/host.md, "Thumbnails") build on the icon face.
- `projects/be3/guides/beui/components.md` describes collections in place of trees and tile grids.

## Steps

1. **The root and `CollectionTree`.** `Collection` with keys, items, single selection, rename
   (its field built from the text input parts), pastes, row menus (from the menu parts),
   typeahead, opening, reveal, and dragging (`RowDrag`, `RowDrops`); `CollectionTree` and the
   item part. Styled's `Tree` becomes the tree face over them, and every `unstyled::Tree` user
   moves (the files pane, the workspace's picker, the inspector, the dock host, beui-demo,
   beui-tests).
   `unstyled::Tree` is deleted. Touches beui-components-unstyled, beui-components-styled and
   those users.
2. **`CollectionGrid` and the files pane.** The grid arrangement and styled's icon face, tile
   sizes from tokens; `TileGrid` is deleted. The files pane switches arrangement on one
   `Collection`, deleting `row_drops`' `container`, its rename field and `Shape`'s pixel consts.
   The demo page switching arrangements, with paintings. Depends on: step 1.
3. **`CollectionList`.** The flat arrangement and a row face; `unstyled::ListRow` users move to
   it. Styled's `ItemList` is built on it in projects/be3/plans/beui_styled_semantic.md step 5. Depends on:
   step 1.
4. **Multiple selection** in the root, for every arrangement: shift and control clicks, shift
   with the arrows, dragging several items, and the files pane acting on all of them. Depends
   on: steps 2 and 3.

## Later

- **A column view** (Finder's columns): another arrangement over the same root, showing one grid
  per level of a key's ancestors.
- **Other collection components.** Menus with submenus, the treemap, tables and the search list's
  grid of results each have their own items and keys today: `MenuNode`,
  `TreemapItem`, `Table`'s roles with no navigation, `SearchList`'s `columns`. They move onto the
  same root, each as an arrangement, once tree, grid and list have shown it works. The treemap is the
  same hierarchical data as the tree, sized; tables add columns; menus add actions with
  shortcuts. Those are extras on items, not other models.
