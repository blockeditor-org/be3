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

### 2. A roving composite item (done)

Done: `Roving<K>` (`roving.rs`) is public, with `RovingOptions` (`disabled`, which the Tab stop,
the arrows, typing and the hand-off skip, and `follow`, for a selection that follows the
focus), `navigate` by a `Navigation` (`RovingLayout::Column`, `Row`, `Line`, `Columns(n)`,
`Wrapped`, optionally wrapping; Home and End; PageUp and PageDown in a column or wrapped items
by the nearest scroll's viewport, else the window), `at` kept current as items are put in or
taken out, and the menu types renamed `ItemMenus`, `ItemMenu` and `ItemContextMenu` and moved
there. `unstyled::CompositeItem` sits on it (`role`, `label`, `description`, `selected`,
`toggled`, `expanded`, `level`, `cursor`, `press_clicks` (off for a tree row, whose face picks where a press selects), `on_click`, `on_activate`, `on_key`, `on_text`, a
`CompositeItemHandle`). Tree, TileGrid, Treemap (its own spatial arrows, `Roving`'s focus and
hand-off), the calendar's days, months and years (`GridCell`), `TimeOption` (`ListBoxOption`;
its pages stay an hour or four rows) and `Choice` (`Tab`/`RadioButton`, `follow` selecting)
are built on it. beui-demo's Selecting page shows a plain grid of items; beui-host's
`a_roving_focus_keeps_one_tab_stop_that_follows_the_focus` tests `Roving` alone, and the
`nested_paste` fixture has a field inside its text listener, which `nested_paste_field.drive`
(in `src/drive_native/`, natively only) pastes into: the web run's paste is a synthetic paste
event, which no browser types into a field, so the HTML core's stop at the field cannot be
driven there. `RovingOptions::hand_off` (on by default) is off for the dock's tab bar (`Choice`'s
`hand_off=false`): a dock tab carried to another bar leaves the keyboard to its content rather
than handing it to the tab left in its place. A focused item taken away with items before it
in one update hands the focus to the first item after it that stays.

Differences from the original text: an item is disabled through its `Roving`'s `disabled`
only, so `CompositeItem` has no `disabled` prop that could disagree with it. The calendar keys
its cells by their place in the grid (a day's offset from the first shown, a month's number, a
year's offset in the page), so paging a month keeps its cells as before; its date arithmetic
stays its own `on_key`. The page size comes from `TreeNode::enclosing_scroll` (the nearest
`Offset`'s position natively, a beui-moved scroll on the HTML core), not a context from
`unstyled::Scroll`: `view!` builds a tag's children before its body, so a context the Scroll
provided would not reach items passed to it as children. On the HTML core a browser scroll
(one without stops) does not answer, so the window sizes the page there.

### 3. MenuEntry (done)

Done: `unstyled::MenuEntry` (named so because `menu::MenuItem` is the description of an item
that callers build menus from, and stays that) is a `CompositeItem` read as a menu item, a
checkbox item or a radio item by `checked` and `radio`, with `on_hover_move` (which
`CompositeItem` now takes) for the submenu delay and grace (`heading_into`) and `on_text` for
the menu's typeahead. `MenuRow`, `MenuTile` and `MenuBackRow` are built on it, and menu.rs's
`Focus` is a `Roving<Focus>` whose first key is the list's own node (`Focus::Root`, the Tab
stop while no item has the focus) and whose `None` is `Focus::Away`. Disabled menu items keep
the focus, as the APG has them: `RovingOptions::focus_disabled` lets the Tab stop, the arrows
and the hand-off reach a disabled item, which still ignores presses and which typing skips.
`RovingOptions::controlled` lets only the menu write the focus: a row that takes the keyboard on
its own (handed it back as a submenu closes, pressed, tabbed onto) does not move it, as the old
`focus_request` buttons did not. It differs from `hand_off` (off for the dock's tab bar), which is
about the focused item being taken away; a controlled menu still hands the focus on then, from
the place the focus was last sent to. The menu keeps its own arrow keys (rows that wrap, grids of tiles among them, Left and Right
into submenus and groups), as the treemap does. An entry's role is read once, when it is
built: `checked` turning from `None` to `Some` does not make a plain item a checkbox item.

### 4. ListRow, list box options, the combobox trigger (done)

Done: `ListRow` is a `CompositeItem` read as a `ListBoxOption` (selected or not), with
`on_activate` only while `activates`; as a row stands alone, its own Tab stop, each holds a
`Roving` of one item. That is the only way a `ListRow` gets its `Roving` while no composite
holds `ListRow`s (none does: every one is placed alone in an app's list). The composite that
first does (a list box of rows) gives them its own `Roving` in place of the one each makes,
through a context it provides to the rows it builds (a render prop, as `view!` builds a tag's
children before its body), so a row in a composite joins that one and never makes its own. Its face takes a `CompositeItemHandle`. `SearchList`'s rows are
`CompositeItem`s on a `Roving` whose focus is the highlight (`RovingOptions::focus`, the
caller's `highlighted` signal) and whose items never take the keyboard
(`RovingOptions::active_descendant`: no Tab stop, no focus on a press, the field names the row
as its active descendant); `SearchList`'s raw `accessibility: Func<K, Node>` is gone, for
`row_label`, `row_selected` (Select's chosen option; else the highlighted row reads as
selected) and `row_toggled` (the command palette's checked items), with the role
`ListBoxOption` and disabled rows from `enabled`. `unstyled::ComboBoxTrigger` is Select's
trigger (role `ComboBox`, `label`, `value`, `expanded`, `disabled`, `on_click`, and `on_step`
for Up, Down, Home and End while the list is closed), and Select's raw `accessibility` prop is
gone. Nothing gives a Button the `ComboBox` role. Tests: beui-host's
`a_list_row_activates_on_a_double_press_and_enter_and_reads_as_a_selected_option`; the HTML
painting of styled list rows reads `role="option"` for `role="button"`.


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

### 5. Link (done)

Done: `unstyled::Link` (role `Link` with its URL, `label`, `glyph`, `href`, `disabled`,
`on_click`, a `LinkHandle` and a `LinkApi`; an `<a>` the browser follows on the HTML core,
with no `href` while disabled), which `styled::Link` sits on and beui-demo's Pressing page
shows with a face of its own. Button has no `href` and no `<a>` branch, only `submit`'s, and no
`accessibility`: its node comes from `role` (a debug assertion holds it to `Button`,
`DisclosureTriangle`, `RadioButton` or `Switch`) and typed props, two of them new:
`has_popup` (`PopupTrigger` passes it, and `PopupTrigger`, `Popover` and `MenuButton` lost
their own raw node props, which nothing passed) and `status`, a state read out after the name
that no tooltip shows (be-app-desktop's window chips: "Not running", "Hidden"). Tests:
beui-host's `a_link_reads_as_a_link_with_its_url` and the HTML core's
`a_disabled_link_has_no_href_on_the_html_core`.


Add `unstyled::Link`: role `Link`, `href`, `disabled`, `on_click`. On the HTML core it is
an `html::A`, which is the `href` branch now in button.rs. It has a handle with hover, active and
focus. `styled::Link` sits on it. Delete `href` and the `<a>` branch from Button, which keeps
only the `submit` branch. Then remove `accessibility` and `role=Link` from Button.

Tests: the HTML-core link test and paintings stay the same. Add a beui-host test that a Link
is a `Link` node with its URL, and that a disabled Link has no `href` on the HTML core.
Add unstyled Link to beui-demo next to the styled one.

### 6. Guides (done)

guides/beui/components.md's Buttons bullet says what Button is for and names `CompositeItem`,
`MenuEntry`, `ListRow`, `Link` and `ComboBoxTrigger`; its Composites bullet covers `Roving`;
guides/beui_keyboard.md's Control conventions say composites use `Roving`.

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
