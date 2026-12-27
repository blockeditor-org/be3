# Who owns a finger is the core's; what the finger does is unstyled's

Each `Interactive` declares, as one prop (`takes: FingerClaim`, in `beui-types/src/finger.rs`),
which finger movement it takes: none, movement along an axis, all movement, movement after a
hold, or a drawing surface's (all movement, from a finger only while the user lets fingers draw).
The claim also says where on the node it holds (`within`, the whole node unless given an
`Area`) and whether it takes two fingers' pinch. The core arbitrates with that declaration;
unstyled recognises gestures in what it is given.

- **Natively**, once a finger has moved past the core's slop and settled on an axis, the innermost
  node that takes that axis owns the finger and every other listener gets a cancel
  (`beui-core/src/interact/pointer.rs`, `offer`). A horizontally swiping row inside a vertical
  scroll works this way.
  A claim holds only where its `within` covers the point the finger landed: elsewhere it
  counts as taking nothing, so it neither owns the finger nor keeps it from losing it. be-host's
  `AppView` claims `drawing().within(pen_surface)`, so natively, while `canvas_touch` lets
  fingers draw, a finger landing on a pen surface is the app's whichever way it moves, and one
  landing beside it goes to whatever scrolls there (beui-host's
  `a_finger_landing_outside_a_narrowed_drawing_claim_is_lost_to_the_scroll_around_it`).
- **On the HTML core** the browser's own scroller is a contender, and it decides when a touch
  starts, from CSS alone. The core maps the claim to `touch-action`. On a node whose claim holds a
  finger held still (`FingerClaim::hold`, projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md) it
  times the hold, blocks the browser's
  pan with a non-passive `touchmove` once the hold has happened, and turns off the browser's own
  long-press callout, menu and text selection; those listeners are attached only while the
  node lifts on a hold, as a non-passive `touchmove` makes the browser wait on the page before
  every scroll. A loser hears `pointercancel`, which the core
  delivers as the same cancel. Where both contenders are beui's (a row inside a scroll that owns
  its fingers), the HTML core settles them with the same rule as native, one pure function both
  cores call.
- **Unstyled** declares the claim on the `Interactive` each recogniser builds (a slider its axis,
  a swipe row horizontal, a canvas everything, a reorder handle after a hold, a button nothing),
  so styled code and apps never write one. A touch drag starts when the core grants the finger,
  not at the recogniser's own threshold, so the two never disagree; a mouse has no contest and
  the recogniser uses its own threshold.

This is the touch half of projects/be3/decisions/beui_hit_areas_are_declared.md: a core that decides before
beui code runs has to be told ahead of time. `takes` replaced `touch_drags`, `gesture_area`, the
drawing area and the claim a long-press drag made; whether a finger held still is a node's
is its claim's `hold` (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md).

Two props that look like finger claims stay apart from it:

- `claims` (modifier claims: alt-drag and the like take a press before the controls under it)
  covers any pointer, the mouse and pen as much as a finger, and is decided at the press, not
  when a finger has moved. Folding it in would make a mouse-only rule look like a touch rule.
- `touch_target` (formerly `claims_touch`) says where on the node a finger lands on it rather than
  on a control within `TOUCH_REACH`: the whole node unless given an `Area`, which for a selectable
  area is the lines of its text. Only a node that is one whole is reached from beside it. It is
  about where a finger lands, before it moves; `takes` is about movement after it lands. A region
  that only watches (a terminal) turns it off and still takes no movement, and a canvas takes all
  movement and is still a target. What claims the press where the finger is (a selection's handle)
  and an embedded app under it win over a control beside them too.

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
