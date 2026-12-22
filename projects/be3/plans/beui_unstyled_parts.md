# beui unstyled: components as parts styled by composing

Depends on: none at the plan level; see each step.

Implements projects/be3/decisions/beui_unstyled_is_styled_by_composing_parts.md. Parts that register with a
root order their items with `beui_view::nodes::sort_in_document_order` (which calls
`Backend::sort_in_document_order`, `projects/be3/crates/beui-view/src/contract.rs`).

Components are parts, or hand a handle to a face. Beside them unstyled still has:

- several named render slots on one component (`NumberInput`, `ColorInput`, `DateTimeField` and
  `DateTimePicker`);
- 27 imperative `*Api` refs;
- `use_*` hooks (`use_drop_site`, `use_frame_anchor`, `use_overlay_presence`, `use_modal`,
  `use_layer`);
- state built outside the view.

What still takes a length needs it to say what a press means, or how far off is off: a slider's, a
colour area's or a wheel's `thumb` and `ring_width`, a toast's `travel`, a dialog's `sheet_below`.

## Done means

- No unstyled prop takes a colour, padding, size, radius, font, easing, spring or look struct.
  Every `*Style`, `*Look` and `*Curves` is gone.
- Composite components are parts the caller places, named `ComponentPart`, finding their root
  through context. Styled components compose them with `Frame` and `Text` and other styled
  components. No component takes another's look.
- Motion: unstyled exposes presence, targets and whether a finger holds or a value is settling;
  styled picks the curve or spring, around the part or in its face.
- The minimum hit size of an icon-only button, applied by the styled `ButtonSize` today, is a rule
  of the unstyled layer. An inline one and a toolbar's are smaller or larger on purpose, and a
  toggle, a swatch and a popup's trigger are icon-only without being a `Button`.
- One suffix and one prop name per concept, and `lib.rs`'s 79 flat modules grouped into
  behaviour primitives and widgets.
- `projects/be3/guides/beui/components.md`'s unstyled sections describe parts.
- beui-demo has a page that builds a second, deliberately different brand (a terminal look) from
  unstyled parts alone, for Button, TextInput, Menu, Select, Dialog, Tabs and a `Collection`,
  with a painting.

Trees, tile grids and list boxes are not converted here: projects/be3/plans/beui_collections.md replaces them
with one collection model built from parts.

## Steps

6. **The components with several render slots** listed above, as parts.
7. **Names, modules, guide and the second brand.** One suffix and one prop name per concept,
   `lib.rs` grouped, `projects/be3/guides/beui/components.md`'s unstyled sections, and the terminal-look
   demo page. Depends on: projects/be3/plans/beui_collections.md step 2, for the demo's `Collection`.
