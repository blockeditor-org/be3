# Who owns a finger is the core's; what the finger does is unstyled's

Each `Interactive` declares, as one prop, which finger movement it takes: none, movement along an
axis, all movement, or movement after a hold (and, where it needs it, a pinch). The core
arbitrates with that declaration; unstyled recognises gestures in what it is given.

- **Natively**, once a finger has moved past the core's slop and settled on an axis, the innermost
  node that takes that axis owns the finger and every other listener gets a cancel
  (`beui-core/src/interact/pointer.rs`, `offer`). A horizontally swiping row inside a vertical
  scroll works this way.
- **On the HTML core** the browser's own scroller is a contender, and it decides when a touch
  starts, from CSS alone. The core maps the claim to `touch-action`; for a claim after a hold it
  blocks the browser's pan with a non-passive `touchmove` once the hold has happened, and turns
  off the browser's own long-press callout and menu. A loser hears `pointercancel`, which the core
  delivers as the same cancel. Where both contenders are beui's (a row inside a scroll that owns
  its fingers), the HTML core settles them with the same rule as native, one pure function both
  cores call.
- **Unstyled** declares the claim on the `Interactive` each recogniser builds (a slider its axis,
  a swipe row horizontal, a canvas everything, a reorder handle after a hold, a button nothing),
  so styled code and apps never write one. A touch drag starts when the core grants the finger,
  not at the recogniser's own threshold, so the two never disagree; a mouse has no contest and
  the recogniser uses its own threshold.

This is the touch half of decisions/beui_hit_areas_are_declared.md: a core that decides before
beui code runs has to be told ahead of time. `plans/beui_input_in_unstyled.md` folds today's six
props (`touch_drags`, `claims_touch`, `gesture_area`, the drawing area, `claims` and
`long_press_drag`) into the one claim.

## Why

It is one question on both cores, which movement this element takes, enforced differently by
each: that is what a core mechanism is. Recognition (taps, counts, long press timers, drags,
flings) has no such constraint and is written once in unstyled.

## Rejected

- `touch-action` set by unstyled through a switch on `CORE`, as `Scroll` picks the browser's
  scroller: the native core needs the same declaration to arbitrate between beui's own nodes, so
  it would be written twice. A switch on `CORE` is for choosing a different implementation, not
  for one concept each core enforces.
- Recognisers in the core: they were, twice (native `pointer.rs` and HTML `interactive.rs`), and
  that is what made both cores large.
- Relying on the browser's long press (its `contextmenu` event on touch): its timing varies by
  browser and some never fire it for touch; long press is an unstyled timer over an after-a-hold
  claim.
