# beui unstyled: components as parts styled by composing

Depends on: none. Parts that register with a root order their items with
`beui::reactive::sort_in_document_order` (on the `Backend` trait).

Implements decisions/beui_unstyled_is_styled_by_composing_parts.md. Today unstyled mixes seven
patterns:

- handles passed to a face;
- several named render slots on one component;
- look bundles: `MenuStyle`, `ScrollStyle`, `AnchoredStyle`, `TextInputStyle`, `TextAreaLook`
  with `TextAreaGeometry`, `SlideCurves`, `SheetCurves`, `TreeMenus`;
- colour props: `scrim` on `Modal`, `Dialog`, `Sheet` and the command palette, and the
  `ScrollbarThumb` colour;
- 23 imperative `*Api` refs;
- two `use_*` hooks;
- state built outside the view.

Button, Toggle, Choice, Slider, Calendar, Tree rows, Toasts and Dialog already hand a handle to a
face. The rest still draw from parameters.

## Done means

- No unstyled prop takes a colour, padding, size, radius, font, easing, spring or look struct.
  Every `*Style`, `*Look`, `*Curves` and `TreeMenus` is gone.
- Composite components are parts the caller places, named `ComponentPart`, finding their root
  through context. Styled components compose them with `Frame` and `Text` and other styled
  components. No component takes another's look.
- Motion: unstyled exposes presence, targets and whether a finger holds or a value is settling;
  styled picks the curve or spring, around the part or in its face.
- The rules found only in styled faces move into parts' behaviour or handles:
  - a menu row's leading and trailing marks (`row_marks` in `beui-components-styled/src/context_menu.rs`);
  - a popup at least as wide as its trigger;
  - tabs or segments folding into a select when there is no room (`Collapsing`, becoming an
    unstyled component);
  - the tree's scroll and reveal wiring;
  - a roving-focus `Toolbar` around `arrow_focus`;
  - a sheet's room from its stops and its grip's measured height;
  - the minimum hit size of an icon-only button.
- `MenuList` is public, so a face can lay items out other than as rows in a panel. Trees, tile
  grids and list boxes share one collection model with interchangeable arrangements
  (plans/beui_collections.md).
- One suffix and one prop name per concept, and `lib.rs`'s 63 flat modules grouped into behaviour
  primitives and widgets.
- `guides/beui/components.md`'s unstyled sections describe parts.
- beui-demo has a page that builds a second, deliberately different brand (a terminal look) from
  unstyled parts alone, for Button, TextInput, Menu, Select, Dialog, Tabs and Tree, with a
  painting.

## Steps

Each step converts the components named, rewrites their styled faces as compositions, and
accepts the paintings that change.

1. **Scroll.** `Scroll`, `ScrollViewport`, `Scrollbar`, `ScrollThumb`, like Radix's ScrollArea.
   It removes `ScrollStyle` from the 8 components that take it.
2. **Anchored popups and menus.**
   - `Popover`, `PopoverTrigger`, `PopoverPanel`;
   - `Menu`, `MenuTrigger`, `MenuItems`, `MenuItem`, `MenuSeparator`, `MenuSub`;
   - the touch sheet and toolbar forms of a menu as parts too.
3. **Modal, Dialog and Sheet.** `DialogBackdrop`, `DialogPanel`, `DialogTitle`,
   `DialogDescription`, `SheetGrip`, `SheetPanel`. The `scrim` colours go.
4. **TextInput and TextArea.**
   - New parts: `TextCaret`, `TextSelection`, `TextPlaceholder`, and `TextChip` and
     `TextWidget` for runs and widgets.
   - The gutter and table rules are parts too.
   - Font and colour come from the `Text` the caller places for runs.
   - `TextAreaGeometry` shrinks to what layout needs, and the em ratios become fields.
   - A single-line field needs no block, chip or widget geometry.
5. **Select, the search list, Tree and Choice**, composed from the parts above.
6. **The remaining look-taking components**, found with
   `grep -rn "Style\|Look\|Curves\|: Prop<Color>" crates/beui-components-unstyled/src`.
