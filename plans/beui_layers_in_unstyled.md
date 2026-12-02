# beui: layer policy and text selection in unstyled

Depends on: none. It puts `Overlay` behind the `Backend` trait with its props struct
(plans/beui_core_contract.md, step 1).

Implements decisions/beui_behaviour_lives_in_unstyled_components.md for layers. The policy of the
layer stack (modal policies and levels, focus trapping, what dismisses, where Escape and back go,
what a press outside does) is written twice: native `beui-core/src/layer.rs` (`impl Document`:
`dismiss_target`, `escape_index`, `back`, `press_outside`, `focus_blocked`), `back.rs` and
`focus_scope.rs`, and HTML `beui-core-html/src/overlay.rs`, `back.rs` and `focus.rs`. Only the
placement maths is shared (`beui-types/src/layer.rs`). `Overlay` has 18 props across placement,
modality, scrim and windows, and `beui-view/src/components/overlay.rs` holds presence and
`OverlaysWithin`, which are policy.

## Done means

- The cores keep mechanisms: stacking order of layers, inertness and hit filtering below a layer,
  keeping focus inside a subtree, and reports of a press outside a layer, Escape and back.
- `Overlay` takes an anchor, placement, bounds, a level, what it makes inert and the window it
  draws in (`shown_in`). Its scrim is a `Backdrop` marker the caller places in its content (the
  `DialogBackdrop` part of plans/beui_unstyled_parts.md builds on it); `window` belongs to
  `Window`.
- Unstyled's `Modal`, `Popover`, `Dialog`, `Sheet` and `Toasts` own the policy: what dismisses
  them, the order Escape and back visit them, which policy blocks what, presence and lingering
  while a face animates out. It is written once.
- `Selectable` leaves the base layer (decisions/beui_base_layer_kept_small.md): natively an
  unstyled composition over `Interactive`, on HTML the browser's selection over a region it may
  select in, picked in unstyled on `CORE`, over the mechanisms in `beui_view::selection`.
- The shared beui-tests scripts for overlays, dialogs, back and selection pass on both cores
  unchanged.
- Rough size: native `layer.rs`, `back.rs` and `focus_scope.rs` lose about 500 lines, HTML
  `overlay.rs` and `back.rs` about 400; unstyled gains about 600.

## Steps

1. Core reports (press outside, Escape, back) and the inert and focus-containment mechanisms,
   behind the `Backend` trait; unstyled `Modal` drives them, and the policy code in both cores goes.
   Landed so far: the reports and facts (`beui::layers`, the base `Overlay`'s `on_escape`,
   `on_press_outside` and `on_closed_with_parent`), and the policy, written once in unstyled
   (`layer_policy`, run by the document's `layer_stack`; `unstyled::Overlay`, `use_layer`,
   `use_window_layer`, `on_back`, `dismiss_layer`, `escape_layer`). Native `dismiss_target`,
   `escape_index`, `deliver_to`, the back handler registry and HTML's target choice are gone.
   The base `Overlay` takes `inert_below`, `takes_input` and `contains_focus`; `LayerPolicy`
   lives in unstyled.
2. Popovers, sheets, toasts and menus onto the same unstyled policy; `OverlayPresence` and
   `OverlaysWithin` move to unstyled. Done: they live in unstyled's `presence.rs`, run by
   `unstyled::Overlay` (which `styled::Overlay` now is); the base `Overlay` shows its content
   exactly while `open` holds. Toasts, `Floating`, the text area's widget popups and the dock's
   revealed band and fullscreen layer use the unstyled one.
3. Scrim out of `Overlay`: a base `Backdrop { color, radius }` the caller places in the
   overlay's content marks the overlay's scrim. It is a marker and not an arbitrary subtree
   because the core still lays the scrim over the blocked region, counts it in the layer's covers
   for presses and embeds, derives modality to assistive technology from it, and hands a host
   that paints scrims itself across apps (`Context::hosts_scrims`) a colour and a radius. Modal,
   Dialog, Sheet, Window and the command palette place one from their `scrim` colour until
   plans/beui_unstyled_parts.md step 3 makes it the `DialogBackdrop` part. `window` moves off the
   base `Overlay` onto a base `WindowLayer`, which only `Window` uses; `Window` and
   `WindowAnchor` move to unstyled and `Window` gets presence, modality and `OverlaysWithin`
   counting back. `WindowHandle` and `use_window` stay in beui-view with the window mechanisms
   (`opens_windows`, `placed_windows`, `locked`, `clear_window`): beui-view's action registry, key
   listeners, `Root` and `use_viewport_size` read the window something is built in. `shown_in` stays on the base
   `Overlay`: Modal, the command palette, the dock dialog and be-sdk-beui's popover draw an
   in-window layer in another window with it.
4. `Selectable` to unstyled. Done: `unstyled::Selectable` (`selectable.rs`, `selectable/native.rs`,
   `selectable/browser.rs`) picks by `CORE`; `beui_view::selection` holds the mechanisms both
   use, each core answering what it has (the native row registry, `texts_under`,
   `scroll_toward`; the browser's selected text, select all and selectable region).
5. Update `guides/beui/overlays.md` and `guides/beui/text.md`'s selection section.
