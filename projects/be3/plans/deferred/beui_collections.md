# beui collections: more arrangements

Depends on: none.

Set aside until the user picks them up. `Collection` is one model with interchangeable arrangements
(projects/be3/guides/beui/overlays.md, "Collections"); these would join the tree, the grid, the list
and the groups.

- **A column view** (Finder's columns): another arrangement over the same root, showing one grid
  per level of a key's ancestors.
- **Other collection components.** Menus with submenus, the treemap, tables and the search list's
  grid of results each have their own items and keys today: `MenuNode`,
  `TreemapItem`, `Table`'s roles with no navigation, `SearchList`'s `columns`. They move onto the
  same root, each as an arrangement, once tree, grid and list have shown it works. The treemap is the
  same hierarchical data as the tree, sized; tables add columns; menus add actions with
  shortcuts. Those are extras on items, not other models.
