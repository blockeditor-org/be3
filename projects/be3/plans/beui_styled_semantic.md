# beui styled: an API of intent

Depends on: none at the plan level; see each step.

Implements projects/be3/decisions/beui_styled_api_is_semantic.md.

## Where it stands

Single widgets are already close to the bar: Checkbox, Switch, Select, Tree, Table, Dialog with
`DialogAction` roles, and menus as `MenuNode` data would port almost unchanged. What blocks a port
is everything around them.

**Apps assemble layout by hand,** with `Frame` as a CSS box (width, height, padding, fill,
radius, border, translate, rotate, opacity):
- 437 `<Frame`s, 1097 `<List`s, 760 `spacing=`, 128 `Size::Custom` and 221 private token consts;
- a list of facts (a label over or beside a value nobody edits, such as the file tree's Inspect)
  is hand-built;
- empty and loading states are ad hoc.

**Parallel forms:** 3 single choices, `RadioGroup`, `SegmentedControl` and `Select`.

## Done means

- New semantic components replace what apps rebuild, and the app code that rebuilt them is gone.
- Density comes from `provide_density`.
- `SegmentedControl` and `RadioGroup` stay components of their own, on the parts of
  `unstyled::Choice`, and there is no styled `Tabs`: more views than fit in segments are rows that
  open pages (projects/be3/decisions/beui_segments_do_not_collapse.md).
- Spacing keeps its sizes: `Page`, `Section` and `Form` decide the spacing that matters, and the
  rest is an app's own layout.

## Steps

9. **Settings.** Move be-app-settings onto the settings components left.

Each step updates the guides for what it changes.

## Kept

- `Frame` and `List` stay in styled for layout `Page`, `Section` and `Form` do not
  cover. Lists keep their props (projects/be3/decisions/beui_list_props_over_row_column_aliases.md).
