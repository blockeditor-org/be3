# beui collections: one model, interchangeable arrangements

Depends on: none at the plan level; see each step. It is written as parts
(projects/be3/decisions/beui_unstyled_is_styled_by_composing_parts.md) and replaces the
list boxes projects/be3/plans/beui_unstyled_parts.md leaves out.

A collection's selection, renaming, menus, pastes and dragging are `Collection`'s, whichever
arrangement is in it, as projects/be3/guides/beui/overlays.md ("Collections") describes: the tree and the grid
are done, and the files pane switches between them on one collection. What is left is flat lists,
which each still select in their own way, and selecting several items.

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
- **The collection behaves one way, with no props for it:**
  - a plain click selects one item and opens it (`on_open`), as Space and Enter do,
    with how many clicks that was, as Enter and a double click take an item in a picker;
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

- Multiple selection works in every arrangement: shift and control (command) clicks, shift with
  the arrows, and dragging several items.
- The files pane's host tests and the drop tests keep passing; the large-icon tiles' thumbnails
  (projects/be3/guides/blocks/host.md, "Thumbnails") build on the icon face.
- Lists with a selection are collections, with one row face.

## Steps

3. **`CollectionList`.** The flat arrangement and a row face, for the rows that are a list with a
   selection: they move to it. Rows that stand alone and act as buttons (Wi-Fi's "Other network…",
   calendar events, notifications) don't belong in a collection; they get `Item` from
   projects/be3/plans/beui_styled_semantic.md step 5, which deletes `unstyled::ListRow`.
4. **Multiple selection** in the root, for every arrangement: the gestures above, and the files pane
   acting on all that is selected. Depends on: step 3.

## Later

- **A column view** (Finder's columns): another arrangement over the same root, showing one grid
  per level of a key's ancestors.
- **Other collection components.** Menus with submenus, the treemap, tables and the search list's
  grid of results each have their own items and keys today: `MenuNode`,
  `TreemapItem`, `Table`'s roles with no navigation, `SearchList`'s `columns`. They move onto the
  same root, each as an arrangement, once tree, grid and list have shown it works. The treemap is the
  same hierarchical data as the tree, sized; tables add columns; menus add actions with
  shortcuts. Those are extras on items, not other models.
