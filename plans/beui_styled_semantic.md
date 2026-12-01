# beui styled: an API of intent

Depends on: none for steps 1 to 3. Steps 4 to 8 build styled components on unstyled parts and
come after the matching steps of plans/beui_unstyled_parts.md.

Implements decisions/beui_styled_api_is_semantic.md and the `beui::canvas` half of
decisions/beui_outside_crates_use_only_the_styled_layer.md.

## Where it stands

Single widgets are already close to the bar: Checkbox, Switch, Select, Tree, Table, Dialog with
`DialogAction` roles, and menus as `MenuNode` data would port almost unchanged. What blocks a port
is everything around them.

**Primitives and faces leak through styled:**
- `beui-components-styled/src/lib.rs` re-exports `Canvas`, `CanvasItem`, `Drawing`,
  `Interactive`, `Layer`, `Overlay`, `Portal`, `Offset`, `VirtualList` and `ListItem`.
- The source lint rejects only the path `beui::primitives`, so outside crates use those names
  through `styled::*`: `CanvasItem` 143 times, `Interactive` 76, `Drawing` 55.
- The lint does not check `unstyled::` at all, and about 19 app and host crates import it, some
  to build their own faces on `unstyled::Button`.

**Apps assemble layout by hand,** with `Frame` as a CSS box (width, height, padding, fill,
radius, border, translate, rotate, opacity):
- 437 `<Frame`s, 1097 `<List`s, 760 `spacing=`, 128 `Size::Custom` and 221 private token consts;
- each app picks its own page padding, from `Space::Md` to `Xl3`;
- labelled fields are rebuilt at least four times (database `Labelled`, logic-grid `Field`,
  file-tree `Field`, settings `Field`);
- be-app-settings rebuilds `SettingsSection` and `SettingsRow` itself;
- grouped lists are hand-built 16 times as a bordered `Frame` around `ActionRow`s;
- empty and loading states are ad hoc;
- dialogs are `Size::Custom(460.0)` wide.

**Parallel forms:**
- 11 button kinds: `MenuButton`, `SplitButton` and `Popover` each repeat the button's `variant`,
  `size`, `glyph` and `icon_only`;
- 8 row kinds: `RowFace`, `ListRow`, `ActionRow`, `SettingsRow`, `SettingsLink`, `TreeRowFace`,
  `MenuRows`, `TableRow`;
- 5 toolbars: `ToolPill`, `ActionBar`, `FormatBar`, be-sdk-beui's `Toolbar` and the dock's bar
  surface;
- 5 single choices: `RadioGroup`, `SegmentedControl`, `Tabs`, `Select`, `Collapsing`.

**Geometry and states in public props:**
- `SearchList`'s `list_height: f32`, `Sheet`'s `stops: Vec<f32>`;
- `bounds: Rect` on `Popover`, `Tooltip`, `Select` and `ContextMenu`, and `Popover`'s `at: Pos2`;
- exported pixel consts (`DIALOG_WIDTH`, `PICKER_WIDTH`, `SHEET_STOPS`, ...);
- `RowFace`'s `hovered`, `ButtonVariant::fill(disabled, hovered, active)`;
- `ColorRole::AccentHover`, `DangerFillActive`, `ScrollThumbHover`;
- Button's `capture_presses` and `press_focus`.

`TextStyle::PARAGRAPH` means muted text.

## Done means

- Outside beui's crates, `unstyled::` and the primitives are reachable only through `beui::canvas`,
  enabled per crate; the lint checks it. Canvas, map, game, video timeline and presentation
  surfaces use it; nothing else needs it.
- New semantic components replace what apps rebuild, and the app code that rebuilt them is gone:
  - `Page` (title, padding, width cap, scrolling) and `Section`;
  - `Form` and `Field` (label, description, error), placing the label beside or above by size
    class;
  - `ItemList` (`grouped`, selection) and `Item` (label, detail, glyph, an accessory: chevron,
    check, switch, value; a role; `on_activate`), replacing `ListRow`, `ActionRow`,
    `SettingsRow`, `SettingsLink` and the hand-built grouped lists;
  - `EmptyState` (title, message, action, a loading form).
- One `Button` with a `role` (primary, normal, destructive, cancel, matching `ActionRole`) and an
  optional `menu` or `popover`, replacing `ButtonVariant`, `ButtonSize`, `MenuButton`,
  `SplitButton` and the button half of `Popover`. Quietness comes from context: a button in a
  toolbar is plain. Density comes from `provide_density`.
- One `Toolbar` of actions with a placement (top, floating, docked), replacing `ToolPill`,
  `ActionBar` and be-sdk-beui's `Toolbar`.
- One `Choice` with a style (auto, tabs, segments, radios, menu; auto folds into a menu when
  there is no room).
- No public prop takes `f32`, `Pos2`, `Rect`, `Color`, `Easing` or `Spring`:
  - dialogs are small, medium or large;
  - sheets take detents;
  - popovers, tooltips and selects are anchored to a node;
  - a search list fills or takes a `Size`.
- Spacing names a relationship: related, group, section. Every `Space`-taking public prop takes
  it.
- `ColorRole` is intent only, plus `Custom` for content colours. The state shades, and faces such
  as `RowFace`, `ButtonFace`, `TreeRowFace` and `ButtonVariant::fill`, are private.
- A test in beui-components-styled walks the public API (rustdoc JSON, or a list each module
  registers) and fails on a forbidden type outside `beui::canvas`.
- be-app-map's `SELECTION_COLOR` uses `Accent`; `TextStyle::PARAGRAPH` is renamed for what it is.
- `guides/beui/components.md`'s styled sections and `guides/adding_an_app.md` describe the API of
  intent.

## Steps

1. **Close the lint holes.**
   - The lint rejects `unstyled::` outside beui's crates.
   - `beui::canvas` exists and styled stops re-exporting the primitives.
   - Outside crates move to `beui::canvas` or to styled components; each one that cannot is a
     missing component, noted in the PR.
2. **Faces private.** Delete `ButtonVariant::fill` from the API.
3. **The public API test,** with an allow list that the later steps empty.
4. **`Page`, `Section`, `Form` and `Field`.** Move every app.
5. **`ItemList` and `Item`.** Move every app; delete the row kinds.
6. **One `Button`, one `Toolbar`, one `Choice`.**
7. **Semantic sizes, anchors and detents.** Relationship spacing and intent-only colour roles.
8. **`EmptyState`,** and moving be-app-settings onto the settings components.

## Open

- Whether apps keep `Frame` and `List` in styled at all once `Page`, `Section`, `Form` and
  `ItemList` exist, or reach them only through `beui::canvas`. Lists would keep their props
  (decisions/beui_list_props_over_row_column_aliases.md) with relationship spacing, and no
  fills, radii or borders; the counts after step 5 should decide.
