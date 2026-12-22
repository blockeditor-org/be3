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

**The same:** items (`keys`, plus an `item` function: `TreeItem` or `TileItem`), selection
(`selected`, `on_select`, `on_open`), the clipboard (`pastes`, `on_paste`), row menus, typeahead, and
dragging (`drag`, `drops`), with one place type, `RowDrop`, from `row_drops.rs`.

**Different:**

| | `Tree` | `TileGrid` |
|---|---|---|
| rename | `editing`, `on_edit`, `on_rename`, `on_cancel_edit`, with its own field | `on_edit` only |
| hierarchy | depth, expansion, `ancestors`, reveal | one container's children |
| arrow keys | a column, with left and right to collapse and expand | two dimensions |

**What the app writes to cover the difference:**
- **Rename in the grid.** `be-app-file-tree/src/root/icons.rs` builds its own rename field for
  tiles: Escape cancels, Enter submits, leaving finishes, select all on focus.
- **The grid's container.** `row_drops` in `be-app-file-tree/src/root/ui.rs` adds the zoomed-in
  container as the parent of a place among the tiles.
- **Tile sizes** are pixel consts in the app (`Shape` in `icons.rs`).

## The shape

```rust
<Collection item current editing drag drops pastes menu on_open on_activate on_rename …>
  <CollectionTree keys ancestors on_expand>{|entry| …}</CollectionTree>     // or
  <CollectionGrid keys container>{|entry| …}</CollectionGrid>               // or
  <CollectionList keys>{|entry| …}</CollectionList>
</Collection>
```

- **The root owns everything addressed by an item's key:**
  - items (a label and a description, and for a tree its depth and whether it is expandable and
    expanded);
  - selection: a set of keys it holds itself, apart from `current`, the item that is open. When
    `current` changes, it is what is selected;
  - rename, with its field, as `Tree` does today;
  - pastes and row menus;
  - typeahead and opening;
  - scrolling to and revealing the current item;
  - what is dragged and what is taken (`RowDrag`, `RowDrops`).
- **The collection behaves one way, with no props for it:**
  - a plain click selects one item and opens it (`on_open`), as Space and Enter do;
  - a second click or Enter also reports `on_activate`, for a picker, where opening an item only
    shows it as the one to take;
  - control (command) and shift clicks, and shift with the arrows, only select;
  - plain arrow keys move the focus and select nothing;
  - a drag that starts on a selected item carries the whole selection; one that starts on another
    carries only that item, and selects it.
- **An arrangement part owns its keys, layout and arrow keys:** a tree shows a flattened set of rows
  and a grid one container's children, which may not be among them.
  - `CollectionTree`: indentation, expansion, `ancestors`, arrow keys in a column with left and
    right to collapse and expand. A row's parent is the nearest one above it that is less deep, so
    a caller says nothing more of the hierarchy; `ancestors` is for a current item no row shows;
  - `CollectionGrid`: tiles in rows, arrow keys in two dimensions, and the `container` that is the
    parent of a place among them;
  - `CollectionList`: a flat column, arrow keys up and down. It is the one selection model for
    flat lists: styled's selectable `ItemList` (projects/be3/plans/beui_styled_semantic.md step 5) is a
    `Collection` in this arrangement.
- **Every arrangement hands its face one handle:** selected, current, focused, editing, drop target.
  A row face and a tile face draw from the same handle, and place the same parts: the area a press
  selects by, the rename field, the menu button.
- **Switching arrangement swaps only the part.** Selection, a rename in progress and the drag
  state live in the root and survive it.

## Done means

- `unstyled::Tree` and `unstyled::TileGrid` are gone; `Collection`, its arrangements and the parts
  of an item replace them. Styled has a tree face, an icon face with tile
  sizes from tokens, and a row face, and beui-demo has a page switching one collection between
  tree and icons, with paintings.
- The files pane uses one `Collection` with its display choosing the arrangement. Its own rename
  field (`icons.rs`) is deleted.
- Multiple selection works in every arrangement: shift and control (command) clicks, shift with
  the arrows, and dragging several items.
- The files pane's host tests and the drop tests keep passing; the large-icon tiles' thumbnails
  (projects/be3/guides/blocks/host.md, "Thumbnails") build on the icon face.
- `projects/be3/guides/beui/components.md` describes collections in place of trees and tile grids.

## Steps

1. **The root and `CollectionTree`.** `Collection` with everything above, its selection holding one
   key at most; `CollectionTree` and an item's parts. Styled's `Tree` becomes the tree face over
   them, and every `unstyled::Tree` user moves. `unstyled::Tree` is deleted. Touches
   beui-components-unstyled, beui-components-styled and the users.
2. **`CollectionGrid` and the files pane.** The grid arrangement and styled's icon face, tile
   sizes from tokens; `TileGrid` is deleted. The files pane switches arrangement on one
   `Collection`, deleting its rename field, `row_drops`' `container` and `Shape`'s pixel consts. The
   demo page switching arrangements, with paintings. Depends on: step 1.
3. **`CollectionList`.** The flat arrangement and a row face, for the rows that are a list with a
   selection: they move to it. Rows that stand alone and act as buttons (Wi-Fi's "Other network…",
   calendar events, notifications) don't belong in a collection; they get `Item` from
   projects/be3/plans/beui_styled_semantic.md step 5, which deletes `unstyled::ListRow`. Depends on:
   step 1.
4. **Multiple selection** in the root, for every arrangement: the gestures above, and the files pane
   acting on all that is selected. Depends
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
