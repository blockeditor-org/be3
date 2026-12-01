# beui: one typed contract between the two cores

Depends on: none.

beui-view picks a core by swapping modules (`use native as core` / `use html as core` in
`beui-view/src/lib.rs`), and `native.rs` and `html.rs` re-export functions of the same names
with positional arguments (`native::frame` takes 16). A mismatch shows only when the other cfg is
built, and nothing says in one place what a backend must provide. Make the contract a type
(decisions/beui_base_layer_kept_small.md).

## Done means

- One props struct per base node in `beui-view/src/components` (`FrameProps`, `TextProps`,
  `InteractiveProps`, `OverlayProps`, ...), built by the component from its `Prop`s, and one
  `Core` trait with a method per node taking its props and returning a `NodeId`, plus the few
  services every core gives (measure text, focus a node, the document order of nodes). Both
  `native` and `html` implement it; the component bodies call `C::frame(props)`.
- `./scripts/verify` builds both cores' implementations of the trait on every run (the HTML one
  as a check of the wasm target), so a change to a node's props fails at once on both.
- `guides/beui/core.md`'s section on cores describes the trait as the contract.

## Steps

1. Introduce the trait and the props structs for `Frame`, `List`, `Spacer`, `Layers`, `Grid`,
   `Offset` and `Drawing` (the simple ones), moving each `native::x`/`html::x` pair behind it.
2. `Text`, `Canvas`, `VirtualList`, `Portal`, `Replica`, `Root`.
3. `Interactive` and `Overlay` last: `plans/beui_input_in_unstyled.md` and
   `plans/beui_layers_in_unstyled.md` shrink their props, so their structs are written once in
   the shape those plans leave.
4. Add "nodes in document order" to the trait if it is not there: parts that register with a
   root (`plans/beui_unstyled_parts.md`) need it for arrow keys and typeahead.
