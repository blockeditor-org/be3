# beui unstyled: components as parts styled by composing

Depends on: none at the plan level; see each step.

Implements projects/be3/decisions/beui_unstyled_is_styled_by_composing_parts.md. Parts that register with a
root order their items with `beui_view::nodes::sort_in_document_order` (which calls
`Backend::sort_in_document_order`, `projects/be3/crates/beui-view/src/contract.rs`).

Today unstyled mixes seven patterns:

- handles passed to a face;
- several named render slots on one component;
- look bundles: `TextInputStyle`, `TextAreaLook`
  with `TextAreaGeometry`, `SlideCurves`;
- colour props: `scrim` on `Modal`, `Dialog`, `Window` and the command palette, the
  colours of `TextInputStyle` and of native `Selectable`'s selection and handles;
- 27 imperative `*Api` refs;
- `use_*` hooks (`use_drop_site`, `use_frame_anchor`, `use_overlay_presence`, `use_modal`,
  `use_layer`);
- state built outside the view.

Button, Toggle, Choice, Slider, Calendar, tree rows, Toasts and Dialog already hand a handle to a
face. The rest still draw from parameters.

## Done means

- No unstyled prop takes a colour, padding, size, radius, font, easing, spring or look struct.
  Every `*Style`, `*Look` and `*Curves` is gone.
- Composite components are parts the caller places, named `ComponentPart`, finding their root
  through context. Styled components compose them with `Frame` and `Text` and other styled
  components. No component takes another's look.
- Motion: unstyled exposes presence, targets and whether a finger holds or a value is settling;
  styled picks the curve or spring, around the part or in its face.
- A sheet's room, from its stops and its grip's measured height, is on a handle rather than found
  only in the styled face.
- One suffix and one prop name per concept, and `lib.rs`'s 79 flat modules grouped into
  behaviour primitives and widgets.
- `projects/be3/guides/beui/components.md`'s unstyled sections describe parts.
- beui-demo has a page that builds a second, deliberately different brand (a terminal look) from
  unstyled parts alone, for Button, TextInput, Menu, Select, Dialog, Tabs and a `Collection`,
  with a painting.

Trees, tile grids and list boxes are not converted here: projects/be3/plans/beui_collections.md replaces them
with one collection model built from parts.

## Steps

Each step converts the components named, rewrites their styled faces as compositions, and
accepts the paintings that change.

3. **Modal, Dialog and Sheet.** `DialogBackdrop`, `DialogPanel`, `DialogTitle`,
   `DialogDescription`. The `scrim` colours go, `Window`'s too.
4. **TextInput and TextArea.**
   - New parts: `TextCaret`, `TextSelection`, `TextPlaceholder`, and `TextChip` and
     `TextWidget` for runs and widgets.
   - The gutter and table rules are parts too.
   - Font and colour come from the `Text` the caller places for runs.
   - `TextAreaGeometry` shrinks to what layout needs, and the em ratios become fields.
   - A single-line field needs no block, chip or widget geometry.
   `TextInputStyle` and `TextAreaLook` go.
5. **Select, the search list and Choice**, composed from the parts above; their `scroll` slots go. Depends on:
   step 4.
6. **The remaining look-taking components** (`SlideCurves`, `Selectable`'s colours and the
   rest), found with
   `grep -rn "Style\|Look\|Curves\|: Prop<Color>" projects/be3/crates/beui-components-unstyled/src`.
7. **Names, modules, guide and the second brand.** One suffix and one prop name per concept,
   `lib.rs` grouped, `projects/be3/guides/beui/components.md`'s unstyled sections, and the terminal-look
   demo page. Depends on: steps 3 to 6; the demo's `Collection` on projects/be3/plans/beui_collections.md
   step 2.
