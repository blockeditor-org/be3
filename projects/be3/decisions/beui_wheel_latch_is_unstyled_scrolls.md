# The wheel latch is unstyled Scroll's; the core's part is `takes_wheel`

Builds on projects/be3/decisions/beui_behaviour_lives_in_unstyled_components.md: the core has mechanisms,
unstyled components the policy over them.

**What a latch is.** A wheel gesture stays with the scroll that took it: a wheel that moves a
scroll latches the gesture to it, and so do fingers set down on a touchpad. While latched, the
next wheel goes to it before anything inside it, so an inner scroll, a canvas or an embedded
editor carried under the pointer by the scroll takes nothing. The latch lets go when no wheel
comes for `WHEEL_LATCH_TIMEOUT`, when the pointer moves more than `WHEEL_LATCH_SLOP` from where
the last wheel was, when the pointer leaves the scroll, or when the scroll goes. A latched scroll
does not chain at its end to the scroll around it.

**The policy is `unstyled::Scroll`'s** (`wheel_latch.rs`): it decides when it latches, times the
latch on the frame clock, watches its hover for the slop and the leave, and lets go when its
scope is disposed. One latch is held at a time, in one holder for every window: a pointer is over
one window at a time and a scroll lets go once the pointer leaves it, so a latch never reaches a
wheel in another window. A browser's own scroll on the HTML core (one without stops) latches
itself and has no latch of beui's.

**The core's part is `Interactive`'s `takes_wheel`**, a mechanism with no policy: while true, the
node is offered every wheel over it before anything inside it. A wheel it takes, and a gesture's
start and end while it takes wheels, are forwarded to no embedded editor under it: an editor a
latched scroll carries under the pointer hears none of the gesture, where the core's old latch
forwarded it every wheel. A wheel it leaves (turned past the slop) is forwarded and offered as
any other. Fingers resting on a touchpad keep the latch however long they rest, so their lift
reaches the scroll they stretched. Natively the outermost such node on the hit path
is offered it first, then a node taking pinches, then the path, innermost first. On the HTML core
its wheel listener captures, so it hears the wheel on its way in and stops it when taken. The
touchpad's fingers lifted with no fling go to the node that takes the wheel under them. The core
keeps no latch of its own.

Rejected:

- The latch in the core (the native `wheel_latch`, as before): policy in the core, and the HTML
  core had none, so an inner scroll there took a gesture mid-way.
- Modifier `claims` for the latch: a claim also takes presses, so a click just after scrolling
  would go to the scroll, not the row under it.
- A registry in unstyled where every other wheel taker declines while one holds the latch: an
  embedded editor's catcher stops the native path before the scroll around it, so the editor
  would take a latched gesture.
