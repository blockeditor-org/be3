# beui collections: one model, interchangeable arrangements

Depends on: none at the plan level; see each step. It is written as parts
(projects/be3/decisions/beui_unstyled_is_styled_by_composing_parts.md) and replaces the
list boxes projects/be3/plans/beui_unstyled_parts.md leaves out.

A collection's selection, renaming, menus, pastes and dragging are `Collection`'s, whichever
arrangement is in it, as projects/be3/guides/beui/overlays.md ("Collections") describes: the tree and the grid
are done, and the files pane switches between them on one collection; flat lists are in the third
arrangement, and in each of them several items are selected and act together. What is left is the
lists too long to build whole, and the ones that pick a page, a slide or a move.

## The shape

```rust
<Collection item current editing drag drops pastes menu on_open on_rename …>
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
  - rename, with its field;
  - pastes and row menus;
  - typeahead and opening;
  - scrolling to and revealing the current item;
  - what is dragged and what is taken (`RowDrag`, `RowDrops`).
- **The collection behaves one way, and selects several only where `on_select` hears of it:**
  - a plain click selects one item and opens it (`on_open`), as Space and Enter do,
    with how many clicks that was, as Enter and a double click take an item in a picker;
  - where several are selected, control (command) and shift clicks, control with space or A, and
    shift with the arrows, only select; elsewhere a control click opens an item beside;
  - a middle click and control (command) with Enter open an item beside what is shown;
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
  - `CollectionList`: a flat column, arrow keys up and down.
- **Every arrangement hands its face one handle:** selected, current, focused, editing, drop target.
  A row face and a tile face draw from the same handle, and place the same parts: the area a press
  selects by, the rename field, the menu button.
- **Switching arrangement swaps only the part.** Selection, a rename in progress and the drag
  state live in the root and survive it.

## Done means

- The files pane's host tests and the drop tests keep passing; the large-icon tiles' thumbnails
  (projects/be3/guides/blocks/host.md, "Thumbnails") build on the icon face.
- The database's list and board are collections, and so is every list that picks one of its rows.

## Steps

5. **The database's list and board.** Their rows are chosen one at a time but stay `ListRow`s in a
   `Reorder`: a `VirtualList` hands a row from key to key, where a `CollectionEntry` keeps the key it
   was built for, and group headers stand between the rows. An entry that follows its key and
   `Collection`'s own dragging take the `Reorder`'s place.
6. **The presentation's filmstrip.** Its slides are picked one at a time and reordered, with one
   shown.
7. **The settings' sections.** Their links (projects/be3/crates/be-app-settings/src/root/ui.rs) pick
   the one page shown. Some are disabled, which `CollectionItem` does not say yet.
8. **A game's moves.** The table of moves (`be-app-deterministic-game`'s moves.rs) shows the one the
   board is at, with every move a Tab stop.
9. **Selecting several by touch.** Ctrl, Shift and dragging need a mouse or a keyboard.

## Later

- **A column view** (Finder's columns): another arrangement over the same root, showing one grid
  per level of a key's ancestors.
- **Other collection components.** Menus with submenus, the treemap, tables and the search list's
  grid of results each have their own items and keys today: `MenuNode`,
  `TreemapItem`, `Table`'s roles with no navigation, `SearchList`'s `columns`. They move onto the
  same root, each as an arrangement, once tree, grid and list have shown it works. The treemap is the
  same hierarchical data as the tree, sized; tables add columns; menus add actions with
  shortcuts. Those are extras on items, not other models.
