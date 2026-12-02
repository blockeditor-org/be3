# beui: one typed contract between the two cores

Depends on: none.

`Backend` in `crates/beui-view/src/contract.rs` is the contract between beui-view and its two
cores: a method per base node taking that node's props struct, plus the node services every core
gives (`measure`, `scrolled_by`, the `TreeNode` services as `node_*`, `sort_in_document_order`).
`native::Native` and `html::Html` implement it, and `./scripts/verify` builds both
(decisions/beui_base_layer_kept_small.md, guides/beui/core.md "The contract both cores keep").

## Done means

- Every base node goes through `Backend` with a props struct.
- What stays outside the trait is the list below and nothing else.

## Steps

1. `Interactive` and `Overlay` move behind `Backend` with `InteractiveProps` and `OverlayProps`,
   written once in the shape `plans/beui_input_in_unstyled.md` and
   `plans/beui_layers_in_unstyled.md` leave; those plans do it.

## Outside the trait, deliberately

- Handles that hold a per-core value in a private field: `TextGeometry` (`measure.rs`),
  `Painter` and `TextBlock` (`painter.rs`), `Timer` (`animation.rs`), `Escape` (`escape.rs`),
  `SelectableState` (`components/selectable.rs`, which leaves the base layer with
  `plans/beui_layers_in_unstyled.md`) and the data a `TextItem` keeps (`text::ItemData`,
  `text_children.rs`). Putting them on the trait needs an associated type each, for no check
  the shared field does not already give.
- Hooks and helpers that are one function per core with no props: `reactive.rs`, `actions.rs`,
  `drag.rs`, `window.rs`, `animation.rs`, `colors.rs`, `file_picker.rs`, `file_saver.rs` and
  `component_ref.rs` (`tree::set_component_state`), and the per-core helpers they reach in
  `nodes`/`reactive`: `tree_local` and the preference hooks (`use_preferences`,
  `use_preference_layers`, `use_preference_layer`).
