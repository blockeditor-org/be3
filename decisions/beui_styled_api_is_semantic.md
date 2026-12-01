# The styled API says what, not how it looks

The bar for `beui::styled` is that it could be reimplemented with terminal widgets, or with Cocoa
and Android views, and application code would not change. Nobody plans to; it is the measure of
the API.

- Components and props state intent: a page, a section, a form field with its label, a list of
  items with an accessory, an empty state, a toolbar of actions, one choice among several, a
  button's role (primary, normal, destructive, cancel). The styled layer decides padding, widths,
  how a choice is shown when there is no room, and how quiet a button is in a toolbar.
- No public prop takes pixels, points, rectangles, colours, easings or springs. Sizes are
  semantic (a dialog is small, medium or large; a sheet has detents); spacing names a
  relationship (related, group, section) a terminal could turn into cells; a popover is anchored
  to a node, not a rectangle.
- Colour roles are intent (background, surface, control, text, muted, accent, danger, warning,
  success, border) plus `Custom` for content colours. Hover and pressed shades are inside faces,
  which are private.
- Interaction state (hovered, pressed) is never a prop: a terminal or a touch screen has none.
- One way per concept: one button (with an optional menu or popover), one row, one toolbar, one
  choice.
- Custom-drawn content is the explicit exception: `beui::canvas`
  (decisions/beui_outside_crates_use_only_the_styled_layer.md).
- A test walks styled's public props and fails on a raw geometric or colour type outside
  `beui::canvas`, so the bar is checked, not aspired to.

`plans/beui_styled_semantic.md` carries this out.

## Why

An app written against intent gets the platform's conventions, densities and accessibility for
free, and the styled layer can change its look without touching apps. Apps written against a box
model each pick their own page padding, rebuild labelled fields and grouped lists by hand, and
fix dialog widths in pixels, which is what the audit behind the plan found.

## Rejected

- Tokens alone (decisions/beui_styled_components_take_design_tokens.md, which stays true inside styled; `Space::Md`, `Size::Custom`, `ColorRole::AccentHover`): they make pixels
  symbolic, but they still describe geometry and states, not intent.
- Named aliases for list arrangements (`Row`, `Column`): see
  decisions/beui_list_props_over_row_column_aliases.md. Lists keep their props; what changes is
  that spacing names a relationship.
