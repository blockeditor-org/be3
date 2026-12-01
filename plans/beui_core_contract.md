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

Steps 1 and 2 have landed: `Core` is in `crates/beui-view/src/contract.rs`, and `Frame`,
`List`, `Spacer`, `Layers`, `Grid`, `Offset`, `Drawing`, `Text`, `TextItem`, `Canvas`,
`CanvasItem`, `VirtualList`, `Portal`, `Replica` and `Root` go through it. `GridCell` was the
same on both cores, so it is built in the component with no method. `./scripts/verify` already
builds the HTML implementation as wasm (`beui-tests:web-test`) and on the host (each
`html-test`), so the second "done means" needed no change.

3. `Interactive` and `Overlay`: `plans/beui_input_in_unstyled.md` and
   `plans/beui_layers_in_unstyled.md` write their props structs and move them behind `Core`
   (each depends on steps 1 and 2 of this plan), so this plan does not.
4. Landed: `Core::sort_in_document_order`, public as `beui::reactive::sort_in_document_order`
   (natively by each node's path of child indices from the root, on HTML by
   `compareDocumentPosition`), with `beui-tests`' `document_order` script on both cores.
5. Landed: `measure`, `scrolled_by` and every `TreeNode` service (`node_*`) are on `Core`.
   Left on the per-core modules: handles with a private per-core field (`TextGeometry`,
   `Painter`, `Timer`), which would need associated types, and the hooks and helpers
   `reactive.rs`, `actions.rs`, `window.rs`, `animation.rs` and `escape.rs` call. Move those
   when a change to one of them next breaks a core.
