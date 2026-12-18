# beui styled: an API of intent

Depends on: none at the plan level; see each step.

Implements projects/be3/decisions/beui_styled_api_is_semantic.md and the `beui::canvas` half of
projects/be3/decisions/beui_outside_crates_use_only_the_styled_layer.md.

## Where it stands

Single widgets are already close to the bar: Checkbox, Switch, Select, Tree, Table, Dialog with
`DialogAction` roles, and menus as `MenuNode` data would port almost unchanged. What blocks a port
is everything around them.

**Primitives and faces leak through styled:**
- `beui-components-styled/src/lib.rs` re-exports `Canvas`, `CanvasItem`, `Drawing`,
  `Interactive`, `Layer`, `Overlay`, `Portal`, `Offset`, `VirtualList` and `ListItem`.
- The source lint rejects only the path `beui::primitives`, so outside crates use those names
  through `styled::*`: `CanvasItem` 143 times, `Interactive` 76, `Drawing` 55.

**Apps assemble layout by hand,** with `Frame` as a CSS box (width, height, padding, fill,
radius, border, translate, rotate, opacity):
- 437 `<Frame`s, 1097 `<List`s, 760 `spacing=`, 128 `Size::Custom` and 221 private token consts;
- each app picks its own page padding, from `Space::Md` to `Xl3`;
- labelled fields are rebuilt at least three times (database `Labelled`, file-tree `Field`,
  settings `Field`);
- be-app-settings rebuilds `SettingsSection` and `SettingsRow` itself;
- grouped lists are hand-built 16 times as a bordered `Frame` around `ActionRow`s;
- empty and loading states are ad hoc;
- dialogs are `Size::Custom(460.0)` wide.

**Parallel forms:**
- 11 button kinds: `MenuButton`, `SplitButton` and `Popover` each repeat the button's `variant`,
  `size`, `glyph` and `icon_only`;
- 8 row kinds: `RowFace`, `ListRow`, `ActionRow`, `SettingsRow`, `SettingsLink`, `TreeRowFace`,
  `MenuRows`, `TableRow`. Two roles stay apart
  (projects/be3/decisions/an_action_row_and_a_list_row_stay_two_components.md): an action row does something
  (a button shaped as a row), a list row is an item selected in a list or collection. The rest
  are repeats within one of those roles, or faces;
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
  - for the list-row role, `ItemList` and `Item` (label, detail, glyph, an accessory: check,
    value; `on_activate`), replacing `ListRow`. A selectable `ItemList` is a `Collection` in its
    `CollectionList` arrangement (projects/be3/plans/beui_collections.md): one selection model, with the
    styled list as its face;
  - for the action-row role, one `ActionRow` (label, detail, glyph, an accessory: chevron,
    value, switch; a role such as destructive; `on_click`), absorbing `SettingsLink` (a
    whole-row button with a chevron and a modified mark) if that fits the code;
  - grouped action rows as a `Section` with a grouped look, replacing the 16 hand-built
    bordered `Frame`s;
  - `EmptyState` (title, message, action, a loading form).
- One `Button` with a `role` (primary, normal, destructive, cancel, matching `ActionRole`) and an
  optional `menu` or `popover`, replacing `ButtonVariant`, `ButtonSize`, `MenuButton`,
  `SplitButton` and the button half of `Popover`. Its look follows its role, not where it is
  placed. Density comes from `provide_density`.
- One `Toolbar` of actions with a placement (top, floating, docked), replacing `ToolPill`,
  `ActionBar` and be-sdk-beui's `Toolbar`.
- `Tabs`, `SegmentedControl` and `RadioGroup` stay components of their own, on shared parts
  (projects/be3/plans/beui_unstyled_parts.md step 5). None changes into another with the width
  (projects/be3/decisions/beui_tabs_do_not_collapse.md): `Collapsing` and `FirstFit` are gone, tabs that
  don't fit scroll along their row, and segments ellipsize their labels.
- Semantic forms replace the geometry where a concept has one:
  - dialogs are small, medium or large, and the exported pixel consts (`DIALOG_WIDTH`,
    `PICKER_WIDTH`, `SHEET_STOPS`, ...) go;
  - sheets take detents;
  - popovers, tooltips, selects and context menus are anchored to a node or open at the pointer
    that opened them, with no coordinates; a popover on a spot in a canvas takes a point in that
    canvas's coordinates;
  - a search list fills or takes a `Size`;
  - interaction state is never a prop (`RowFace`'s `hovered`, Button's `capture_presses` and
    `press_focus`).

  Props whose number is the honest value stay as they are.
- Spacing names a relationship: related, group, section. Every `Space`-taking public prop takes
  it.
- `ColorRole` is intent only, plus `Custom` for content colours. The state shades, and faces such
  as `RowFace`, `ButtonFace`, `TreeRowFace` and `ButtonVariant::fill`, are private.
- A test in beui-components-styled walks the public API (rustdoc JSON, or a list each module
  registers) and fails on what this plan removed from it: the faces, the state shades and the
  primitives' re-exports.
- be-app-map's `SELECTION_COLOR` uses `Accent`; `TextStyle::PARAGRAPH` is renamed for what it is.
- `projects/be3/guides/beui/components.md`'s styled sections and `projects/be3/guides/adding_an_app.md` describe the API of
  intent.

## Steps

1. **Close the lint holes.** (The lint already rejects `unstyled::` outside beui's crates.)
   - `beui::canvas` exists and styled stops re-exporting the primitives.
   - Outside crates move to `beui::canvas` or to styled components; each one that cannot is a
     missing component, noted in the PR.
2. **Faces private.** `RowFace`, `TreeRowFace` and `ButtonVariant::fill` leave the
   public API.
3. **The public API test,** for the faces and the primitives' re-exports, extended to the
   state shades by step 8. Depends on: steps 1 and 2.
4. **`Page`, `Section`, `Form` and `Field`.** Move every app, including be-app-settings'
   `SettingsSection` and the controls of `SettingsRow`, which are a `Field` in a `Form` if
   that fits the code (otherwise `SettingsRow` stays, and the PR says why).
5. **Rows by role.** `ItemList` and `Item` on `CollectionList`, and the action row with its
   accessories and grouped `Section`s. Move every app; delete `ListRow`, `SettingsLink` (if
   merged) and the hand-built grouped lists. The two roles stay two components. Depends on:
   step 4; projects/be3/plans/beui_collections.md step 3.
6. **No collapsing tabs.** Delete `Collapsing` (`beui-components-styled/src/choice.rs`) and
   `unstyled::FirstFit` (nothing else uses it) with its beui-demo sample and its host tests;
   `Tabs` scroll along their row when they don't fit, keeping the chosen tab in view, and
   `SegmentedControl` ellipsizes. Replace the host test
   `tabs_collapse_into_a_select_when_their_container_is_narrow` with one showing narrow tabs
   scroll, and accept the paintings. Touches beui-components-styled, beui-components-unstyled,
   beui-demo, beui-host's tests.
7. **One `Button` and one `Toolbar`.** The button with a role and an optional menu or popover,
   and the toolbar with a placement; every app moves. `Tabs`, `SegmentedControl` and
   `RadioGroup` stay, rebuilt on the shared parts of projects/be3/plans/beui_unstyled_parts.md step 5.
   Depends on: step 6; projects/be3/plans/beui_unstyled_parts.md steps 2 (menus and the roving `Toolbar`)
   and 5 (`Select` and `Choice` as parts).
8. **Semantic sizes, anchors and detents.** Dialog sizes, detents, anchoring to a node, at the
   pointer or at a canvas point; relationship spacing and intent-only colour roles, with the
   state shades added to step 3's test; be-app-map's `SELECTION_COLOR` and
   `TextStyle::PARAGRAPH` with them.
   Depends on: projects/be3/plans/beui_unstyled_parts.md steps 2 and 3 (anchored popups, dialogs and sheets
   as parts).
9. **`EmptyState`,** and moving be-app-settings onto the settings components left. Depends on:
   steps 4 and 5.
10. **Guides.** `projects/be3/guides/beui/components.md`'s styled sections and `projects/be3/guides/adding_an_app.md`
    describe the API of intent. Depends on: steps 1 to 9.

## Kept

- `Frame` and `List` stay in styled for layout `Page`, `Section`, `Form` and `ItemList` do not
  cover. Lists keep their props (projects/be3/decisions/beui_list_props_over_row_column_aliases.md), with
  relationship spacing once step 8 lands.
