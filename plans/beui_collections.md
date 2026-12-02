# beui collections: one model, interchangeable arrangements

Depends on: none. It is written as parts (decisions/beui_unstyled_is_styled_by_composing_parts.md)
and takes over plans/beui_unstyled_parts.md's item on public navigation models for trees and
list boxes.

The files pane switches between a tree and small or large icons (`Display` in
`crates/be-app-file-tree/src/root/arrange.rs`), as a file manager switches between list and icon
views of one folder. In beui those are two components, `unstyled::Tree` and
`unstyled::TileGrid`, each with its own state, and the app glues them together.

## What they share and where they differ

Both are on the same roving focus (`Roving`, `CompositeItem`, `ItemMenus`), one Tab stop with
arrow keys inside.

**The same:**
- items: `keys`, plus an `item` function (`TreeItem` or `TileItem`);
- selection: `selected`, `on_select`, `on_open`;
- the clipboard: `pastes`, `on_paste`;
- row menus;
- starting a drag: `on_drag_start`.

**Different:**

| | `Tree` | `TileGrid` |
|---|---|---|
| rename | `editing`, `on_edit`, `on_rename`, `on_cancel_edit`, with its own field | `on_edit` only |
| typeahead | yes | no |
| where a drop lands | `TreeDrop::{Into, Among { parent, after }}` | `TileDrop::{Into, Among { after }}`, "the tree's `TreeDrop`, without a parent" |
| hierarchy | depth, expansion, `ancestors`, reveal | one container's children |
| arrow keys | a column, with left and right to collapse and expand | two dimensions |

**What the app writes to cover the difference:**
- **Drag landing.** `be-app-file-tree/src/root/ui.rs`'s `Landing` wraps either API, turns a
  `TileDrop` into a `TreeDrop` by adding the zoomed-in container as its parent, and forwards
  `drag_over`, `shown` and `drag_end`.
- **Rename in the grid.** `be-app-file-tree/src/root/icons.rs` builds its own rename field for
  tiles: Escape cancels, Enter submits, leaving finishes, select all on focus.
- **Tile sizes** are pixel consts in the app (`Shape` in `icons.rs`).

## The shape

```rust
<Collection keys item selected editing pastes menu on_select on_open on_rename on_drop …>
  <CollectionTree ancestors on_expand>{|row| …}</CollectionTree>     // or
  <CollectionGrid>{|tile| …}</CollectionGrid>
</Collection>
```

- **The root owns everything that does not depend on layout:**
  - keys and items (a label and a description, plus what an arrangement asks for);
  - selection, single and multiple (a file manager needs multiple; neither has it today);
  - rename, with its field, as `Tree` does today;
  - pastes and row menus;
  - typeahead and opening;
  - the drag source and landing, with one drop type, `Into(key)` or `Among { parent, after }`.
    A grid always fills its container as the parent.
- **An arrangement part owns layout and arrow keys only:**
  - `CollectionTree`: depth, expansion, ancestors, reveal, arrow keys in a column with left and
    right to collapse and expand;
  - `CollectionGrid`: tiles in rows, arrow keys in two dimensions.
- **An item part hands its face one handle:** selected, focused, editing, drop target, carried.
  A row face and a tile face draw from the same handle.
- **Switching arrangement swaps only the part.** Selection, a rename in progress and the drag
  state live in the root and survive it.

## Done means

- `unstyled::Tree` and `unstyled::TileGrid` are gone; `Collection`, `CollectionTree`,
  `CollectionGrid` and the item part replace them. Styled has a tree face and an icon face, with
  tile sizes from tokens, and beui-demo has a page switching one collection between both, with
  paintings.
- The files pane uses one `Collection` with its display choosing the arrangement. Its `Landing`
  adapter and its own rename field are deleted, and typeahead works in the icon views.
- Multiple selection works in both arrangements: shift and control (command) clicks, shift with
  the arrows, and dragging several items.
- The files pane's host tests and the drop tests keep passing; the large-icon tiles' thumbnails
  (guides/blocks/host.md, "Thumbnails") build on the icon face.

## Later

- **A column view** (Finder's columns): a third arrangement over the same root, showing one grid
  per level of a key's ancestors.
- **Other collection components.** Menus with submenus, the treemap, tables, list boxes and the
  search list's grid of results each have their own items and keys today: `MenuNode`,
  `TreemapItem`, `Table`'s roles with no navigation, `SearchList`'s `columns`. They move onto the
  same root, each as an arrangement, once tree and grid have shown it works. The treemap is the
  same hierarchical data as the tree, sized; tables add columns; menus add actions with
  shortcuts. Those are extras on items, not other models.
