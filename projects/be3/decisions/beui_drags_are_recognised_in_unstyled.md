# A held finger is a claim the core settles; drags are recognised in unstyled

Builds on projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md (owners hear their
press through `on_pointer`) and projects/be3/decisions/beui_touch_claims_are_core_arbitration.md (the core
settles who owns a finger).

**A hold is arbitration.** A finger claim says whether a finger held still on it is its
(`FingerClaim::hold`, `.held()`; `after_hold()` is `none().held()`, and `FingerMoves::AfterHold`
is gone). Both cores time the hold on the frame clock (`LONG_PRESS_DELAY`). When it passes, the innermost owner of the press whose claim holds where the
finger landed keeps it: the press is its alone, the others hear a cancel, nothing the press
deferred to its release (a press outside) happens, and it hears `PointerStage::Held` with the
primary button, after which every movement of the finger is its and the HTML core keeps the
browser from panning. Only that one node keeps a held finger, as only one can follow it. With no
such owner the hold is a secondary press, as a secondary button's is: every owner loses the
press, and the nodes under the finger that take secondary presses hear `Held` with the
secondary button, innermost first until one answers that it took it (a canvas notes where, the
context menu around it opens; a button's own menu keeps the one around it shut). With
neither, a hold does nothing: the press goes on, and lifting the finger clicks, as a phone's
button does; the HTML core ends such a press with an owned `Up` at its release, since a phone's
browser sends no click after a long press. Each owner ends its own press there, so on the HTML
core a long hold on a button in a clickable row clicks the row too, where a tap's click, stopped
by the button, does not. Both cores settle a hold once for its finger, among
every owner of its press, the HTML core from whichever owner's timer fires first, and not once
an owner has taken the pointer or the finger has moved past the drag threshold.

**An owner hears every move of its press on both cores.** Natively the core always handed
owners each move. The HTML core hands an owner each `pointermove` of its pointer from a window
listener while it owns the press (every coalesced sample under `every_sample`), and an owner
that answers a move `true` takes the pointer: the core captures it to the node's element, and
the press then ends with its release wherever that is, an owned `Up`, rather than with the
browser's click. Answering is a no-op natively, where owners already hear every move. This
replaces the HTML core's own threshold, its capture-late juggling and its repeat timer.

**Owners hear a release innermost first.** A press goes down to its owners outermost first and
is released to them innermost first, as the browser's click bubbles: an owner inside another (a
menu button in a toolbar's grip) has clicked before the one around it hears that the press
ended. `Press` clicks before it reports the press let go (`on_pressed_change(false)`), as the
core used to click before it disarmed.

**Unstyled recognises.** `unstyled::Drag`, a value like `Press` (whose presses it composes), is
the one drag recogniser: a press drags past `DRAG_THRESHOLD` (mouse, pen) or
`TOUCH_DRAG_THRESHOLD` (a finger, which has by then settled: an owner that does not take the
axis hears a cancel instead), first at the move that crossed it; from the first move with
`every_sample`; after a hold its claim took; again each frame while held still with `repeat`; and
it hears the drag end with its velocity, a fling. `unstyled::DragSource`, the carry onto the
board, is built on it, as a value too, and `Press` reports its pressed state
(`on_pressed_change`), so `Interactive` gives up `on_drag`, `drag` and the `lifts_*` props,
`repeat_drag`, `on_long_press_drag`, `on_cancel`, `on_active_change` and `key_active`.

**Hover stays on `Interactive`.** `on_hover_change`, `on_hover_move` and `on_pointed_change`
report what lies under a pointer that presses nothing, from hit testing, and whether it has moved
there or a view appeared under it at rest (`PointerRested`). No owned stream carries them, so
moving them would rename a raw callback, not move a recogniser.

## Rejected

- A long press as `Press`'s own timer: the core would still have to be told the press was taken,
  so that the other owners stop, the press outside deferred to the release does not close the
  menu the hold opened, and the scroll's arbitration knows the finger is spoken for. That is the
  claim.
- `DragSource` as a component that is the `Interactive`: it would forward a dozen of its props,
  and a second shape beside `Press`'s.
- Capturing the pointer for every owner at its press on the HTML core: a captured pointer's click
  goes to the capturing node, so an inner node's click would never come.
