# The beui base layer stays small

The base layer is a fixed, small set of nodes (`Frame`, `List`, `Spacer`, `Layers`, `Grid`, `Text`, `Offset`, `VirtualList`, `Canvas`, `Drawing`, `Overlay`, `Interactive`, `Portal`, `Replica`, `Root`, `Selectable`, and natively `Embed`, where a host places an app's surface). New behavior is added as unstyled components composed from them, and a new concern that fits `Frame`'s single-child box model extends `Frame` rather than adding another pass-through node.

## Why

Most things are compositions of the existing nodes (`unstyled::Picture` is a `Drawing` with a size, `Window` an `Overlay` with a `window` spec, `TextArea` and `TextInput` compositions of `Text` and `Interactive`), so they behave the same on every core. A base node is justified only by a primitive the retained tree lacks: a new way to lay out, paint or receive input, as `Portal` (showing a subtree it does not own) was. `Selectable` was kept a base node because each core selects text its own way, natively over the document and on HTML with the browser's own selection (its handles, menu and find in page). That is now a choice unstyled makes on `CORE` (decisions/beui_behaviour_lives_in_unstyled_components.md): natively an unstyled composition over `Interactive`, as its native body already is, and on HTML the browser's selection, which needs only a raw "the browser may select this" flag on the HTML core's `Text`. `Selectable` leaves the base layer with `plans/beui_layers_in_unstyled.md`.

Each base node is a mechanism, and its props say only what that mechanism needs. `Interactive` takes raw input, focus, the input method, hit areas and the finger claim (decisions/beui_touch_claims_are_core_arbitration.md), not recognised gestures, which are unstyled's (`plans/beui_input_in_unstyled.md`). `Overlay` takes an anchor, placement, bounds, a level and what it blocks, not dismissal, scrims or windows (`plans/beui_layers_in_unstyled.md`). `Portal` shows a subtree it does not own somewhere else; `Replica` draws a subtree that keeps its own place and input somewhere else (a carried item's face): different mechanisms, both base.

The two cores implement the base nodes behind one typed contract, a props struct per node and a `Backend` trait (`crates/beui-view/src/contract.rs`), so what a backend must provide is written down in one place.

## Rejected

- A base node for each new widget or effect: most are expressible as arrangements of existing nodes, and every base node needs a body per core.
- A separate pass-through node per single-child concern: `Frame` already carries one prop per concern on one retained node.
