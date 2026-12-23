# The styled API says what, not how it looks

The bar for `beui::styled` is that it could be reimplemented with terminal widgets, or with Cocoa
and Android views, and application code would not change. Nobody plans to; it is the measure of
the API.

- Components and props state intent: a page, a section, a form field with its label, a list of
  items with an accessory, an empty state, a toolbar of actions, one choice among several, a
  button's role (primary, normal, destructive, cancel). The styled layer decides padding, widths
  and how a choice is shown when there is no room. A button's look follows its role, which the
  app states, not where it is placed.
- Where a concept has a semantic form, the prop takes it rather than geometry: a dialog is small,
  medium or large; a sheet has detents; spacing names a relationship (related, group, section) a
  terminal could turn into cells; a popover, tooltip or select is anchored to a node or opens at
  the pointer that opened it, with no coordinates. A point is right where the place is itself a
  point: a popover on a spot in a canvas takes it in that canvas's coordinates.
- Colour roles are intent (background, surface, control, text, muted, accent, danger, warning,
  success, border) plus `Custom` for content colours. Hover and pressed shades are inside faces,
  which are private.
- Interaction state (hovered, pressed) is never a prop: a terminal or a touch screen has none.
- One way per concept: one button (with an optional menu or popover), one row per role, one
  toolbar. Segments and radios stay components of their own, built on shared parts: segments are a
  row of a few short values or views, radios a form's list of options. There are no tabs
  (projects/be3/decisions/beui_segments_do_not_collapse.md).
- `Frame` and `List` stay in styled for layout the semantic components do not cover; lists
  keep their props (projects/be3/decisions/beui_list_props_over_row_column_aliases.md) with relationship
  spacing.
- Custom-drawn content is the explicit exception: `beui::canvas`
  (projects/be3/decisions/beui_outside_crates_use_only_the_styled_layer.md).
- be-tool-fix-rust-source fails on the primitives' re-exports the plan removed from styled, so those
  do not come back.

`projects/be3/plans/beui_styled_semantic.md` carries this out.

## Why

An app written against intent gets the platform's conventions, densities and accessibility for
free, and the styled layer can change its look without touching apps. Apps written against a box
model each pick their own page padding, rebuild labelled fields and grouped lists by hand, and
fix dialog widths in pixels, which is what the audit behind the plan found.

## Rejected

- Tokens alone (projects/be3/decisions/beui_styled_components_take_design_tokens.md, which stays true inside styled; `Space::Md`, `Size::Custom`, `ColorRole::AccentHover`): they make pixels
  symbolic, but they still describe geometry and states, not intent.
- No public prop taking any number, point, rectangle or colour, checked by a test. A point
  is the honest prop for a popover on a spot in a canvas, and a blanket ban pushes such cases
  into workarounds; the semantic forms above cover the cases that have one.
- A button's quietness from its context (plain in a toolbar): an implicit look surprises; the
  role says it.
- One `Choice` whose style is tabs, segments, radios or a menu: they share parts, not a
  component, since their roles differ.
- Named aliases for list arrangements (`Row`, `Column`): see
  projects/be3/decisions/beui_list_props_over_row_column_aliases.md. Lists keep their props; what changes is
  that spacing names a relationship.
