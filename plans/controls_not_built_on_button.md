# Controls not built on Button

Depends on: none.

`unstyled::Button` (`crates/beui-components-unstyled/src/button.rs`) is one pressable control with
one role: it is clicked, or activated with Enter or Space, and reports `on_click`. It has
become the base for every focusable thing that can be pressed, and has collected props for
menus, grids, list boxes, links and combo boxes. This plan moves each of those onto a
component of its own and deletes what nothing needs. Pastes already went to `on_paste` on any
node, and nothing else should go back onto Button.

## What Button keeps

`api`/`ButtonApi` (no caller passes `api`, but ~30 beui-host tests read the state through
`document.api::<unstyled::ButtonApi>(node)`, the test handle every component has; see
guides/beui/components.md, Handles), `content`, `label`, `description`, `glyph`, `icon_only`, `action`, `disabled`, `role` (static,
one of `Button`, `DisclosureTriangle`, `RadioButton`, `Switch`; default `Button`), `expanded`,
`toggled` (new; for `TileButton`'s radio and toggle tiles), `capture_presses`, `tab_stop`,
`press_focus`, a focus request (below), `submit`, `on_click`, `on_click_at` (only the context
menu's More button, which needs the press position), and `on_focus_change`.

The `accessibility: Option<Prop<Node>>` prop is removed. At the moment 2 callers set the role
with `role` and 16 replace the whole node with `accessibility` only to change the role or set
`expanded`, `selected` or `toggled`. After this plan there is one way: the static `role` plus
typed state props. The composite item (step 2) works the same way and takes no raw `Node`.

**The focus trap.** Button's `focused` prop is a request that `Interactive` acts on when it
changes (`beui-view/src/native/interactive.rs`): when it turns true the button takes the
focus, and when it turns false the button gives the focus up if it holds it. `ButtonHandle::focused`
uses the same name for the state "holds the focus". A held `true` does not focus the button
again once the person has moved away. Rename the request on Button and on the styled Button to
`focus_request`, the name button.rs already uses for it internally, and document the edge
behaviour on the prop. Composite items take no focus prop: the roving helper moves the focus.
Renaming the prop on `Interactive` and the other components is a separate change.

## What is deleted

- `on_press`: 0 Button callers (done).
- `cursor`: only choice.rs passes it, and choice.rs moves to the composite item.
- `href`: only `styled::Link` uses it, and Link becomes its own component. The styled
  Button's `href` has 0 callers.
- `on_text`, `on_hover_move`, `on_key`, `accessibility`: each user moves out (below).
- `Pressable` (`pressable.rs`): a second Button with its own `accessibility`. Move its users
  to Button and delete it.

## Steps

### 1. Dead props, one way to set the role (done)

Done: `on_press` and the styled Button's `href` are gone, Button has `toggled`, `focused` is
`focus_request` on both Buttons, and `Pressable` is gone (toast.rs, beui-demo's Pressing page
sample and be-tool-launcher's image moved to `unstyled::Button`). The styled calendar's
`HeaderToggle` now gets `month_toggle_name`/`year_toggle_name` (a `Memo<String>`, read as the
button's name while the face shows the plain month or year label) in place of a `Memo<Node>`.
Kept against the original text: `api`/`ButtonApi` (above). Left for step 5: be-app-desktop's
window chip (`root/windows.rs`) passes `accessibility` to set `toggled` and a description that
must not become a tooltip, and `PopupTrigger` passes one to add `has_popup`; both move when
`accessibility` goes.

Original step: delete `on_press` and the styled Button's `href`. Add `toggled`. Move each
caller that passes `accessibility` only to set the role or the expanded or toggled state onto
`role`, `expanded` or `toggled`: disclosure.rs, tree.rs's `TreeToggle`, `TileButton`, and the
styled calendar's `HeaderToggle`. Rename `focused` to `focus_request` on both Buttons and their
callers, and update the mention in guides/beui/components.md. Move `Pressable`'s users to
Button and delete it. Keep `accessibility` until the last step, because the movers below
still need it.

Tests: the existing beui-host and beui-demo tests pass unchanged, and no painting changes. Add a
beui-host test that reads the accesskit node of a `TileButton` radio tile and of a
`Disclosure` (role, toggled, expanded). Add one that shows `focus_request` focusing a Button
when it turns true and not again while it stays true.

### 2. A roving composite item

`Roving<K>` already exists (`beui-components-unstyled/src/roving.rs`, from the file tree's
icon views): the focus signal, the focused and Tab-stop selectors, `track` (which hands the
focus to the item now in a removed one's place), typeahead, the item nodes, `menu_of`/
`with_menu` and `listen_pastes`. Tree and TileGrid use it. Calendar, time list, choice and menu
still build the same roving focus by hand on Button with `usize` or date keys, and Treemap on
`Interactive`. Add an `unstyled::CompositeItem` component on `Roving`: focusable, with its Tab
stop and focus set by `Roving`. It takes `role` (`GridCell`, `ListBoxOption`, `Tab`,
`RadioButton`, `MenuItem`, `TreeItem`, ...), `selected`/`toggled`, `disabled`, `label`,
`on_click`, `on_activate` (double click and Enter, for items that open), and `on_key` for the
composite's own arrow keys. Its handle has the same state fields as `ButtonHandle`.

Move Tree and TileGrid's items onto it, and Treemap (whose roving is spatial over the rects it lays out, so it takes `CompositeItem` but not `Roving`'s index-based `track`). Then move calendar Year/Day/Month (`GridCell`),
`time_list.rs` `TimeOption` (`ListBoxOption`) and choice.rs's options (`Tab`/`RadioButton`).
What `Roving` lacks for those composites, to add here: disabled items that the Tab stop,
typeahead and navigation skip; shared navigation (next, previous, first, last, optional wrap,
and the grid's `beside`) instead of each collection's own arrow keys; focus following the
selection as an option; its menu types (`TreeMenus`, `TreeMenu`, `TreeRowMenu`, in tree.rs)
renamed collection-neutral and moved to roving.rs; `at` kept current when items before the
focused one are inserted or removed (it is recorded only when an item takes the focus);
PageUp/PageDown sized by the enclosing Scroll's viewport (a context the unstyled Scroll
provides from its `position.viewport`, falling back to the window) rather than the window,
for TileGrid and Tree alike (Tree has none yet). The beui-tests `nested_paste` fixture should
gain a typing field inside the text listener, so the HTML core's stop of a text paste at a
typing element is covered on both cores.

Typeahead stays the composite's job (`typeahead.rs`). `CompositeItem` passes `on_text` through
for it.

Tests: the existing tree, treemap, tile grid, calendar, time list and choice tests keep
passing, with keyboard walking, Tab in and out, and focus after an item is removed. No
paintings change. Add a beui-host test for `Roving` on its own: the Tab stop follows the
focus, and it falls back to the selected or first item when the focused one is removed. Add
`CompositeItem` to beui-demo as a plain grid of items.

### 3. MenuItem

`on_text`, `on_hover_move` and `role=MenuItem` are used only by menu.rs's `MenuRow`, `MenuTile`
and `MenuBackRow`. Add `unstyled::MenuItem` on `CompositeItem`. It adds `on_hover_move` for
the submenu delay and grace (`heading_into`), and the menu's typeahead. Move the three rows
onto it, and change "Rows hear the pointer through `Button`'s `on_hover_move`" in
guides/beui/components.md to name `MenuItem`.

Tests: the menu tests (submenu delay, grace triangle, typeahead, back row) pass unchanged. No
paintings change. Add MenuItem to beui-demo's menu page only if it is reachable on its own.
Otherwise the menu already shows it.

### 4. ListRow, list box options, the combobox trigger

- `ListRow` (`list_row.rs`) uses `on_click_at` with `clicks >= 2` and an `on_key` Enter to
  imitate an item, and puts `selected` on a `Button` role. Rebuild it on `CompositeItem` with
  `on_activate`, role `ListBoxOption` (or `ListItem` where nothing is selected). It stays a
  separate component from `ActionRow` (decisions/an_action_row_and_a_list_row_stay_two_components.md).
  `ActionRow` stays a Button.
- `search_list.rs` rows (focus stays in the field, `tab_stop=false`, `press_focus=false`,
  highlighted rather than focused) become `CompositeItem`s whose `Roving` is driven by the
  highlight and not by the focus. The command palette's and Select's rows reach them through
  `row_accessibility`, which becomes `role` plus `selected`.
- Select's trigger (`select.rs` ~198) is a Button with `on_key` and a `ComboBox` node. Add
  `unstyled::ComboBoxTrigger`. It is a focusable control with role `ComboBox`, `value`,
  `expanded`, and the open and step keys from guides/beui_keyboard.md (Control conventions).
  Select uses it, and `ComboBox` leaves Button's role list.

Tests: the list row, Select and command palette tests pass. Add a beui-host test that a
double click and Enter on a `ListRow` report `on_activate` and Space does not, and that its
node is a selected `ListBoxOption`. No paintings change unless a focus ring moves. If one
does, accept it and say so in the PR.

### 5. Link

Add `unstyled::Link`: role `Link`, `href`, `disabled`, `on_click`. On the HTML core it is
an `html::A`, which is the `href` branch now in button.rs. It has a handle with hover, active and
focus. `styled::Link` sits on it. Delete `href` and the `<a>` branch from Button, which keeps
only the `submit` branch. Then remove `accessibility` and `role=Link` from Button.

Tests: the HTML-core link test and paintings stay the same. Add a beui-host test that a Link
is a `Link` node with its URL, and that a disabled Link has no `href` on the HTML core.
Add unstyled Link to beui-demo next to the styled one.

### 6. Guides

guides/beui/components.md: state what Button is for (the second paragraph above, in one
sentence), and name `CompositeItem`/`Roving`, `MenuItem`, `ComboBoxTrigger` and `Link`.
guides/beui_keyboard.md, Control conventions: composites use `Roving`.

## Decisions to respect

- decisions/beui_behaviour_lives_in_unstyled_components.md: every new component above is
  unstyled, and the styled faces only take handles.
- decisions/an_action_row_and_a_list_row_stay_two_components.md: ListRow and ActionRow stay
  apart. This plan gives each its own base.
- decisions/beui_unstyled_layer_has_no_appearance_defaults.md and
  decisions/beui_styled_components_take_design_tokens.md: no looks in the new unstyled
  components.
- decisions/beui_outside_crates_use_only_the_styled_layer.md: callers outside beui keep using
  the styled components, so the moves stay inside the beui crates. Test code in beui-host uses
  `unstyled::Button` directly and follows the rename.
- decisions/accessibility_tree_always_built.md: every component sets its node from its typed
  props.
