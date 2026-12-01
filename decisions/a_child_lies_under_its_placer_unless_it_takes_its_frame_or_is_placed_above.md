# A child lies under its placer unless it takes its frame or is placed above

Every host composites a placed child under its placer's own pixels, in the hole the placer cut
for it, so whatever the placer draws after the child covers it: a dock's ghost of where a carried
tab would land, a carried tool bar, a drop's highlight or insertion line, a toast, an overlay. A
child goes over its placer only when it has to: it takes the placer's frame over (an active or
live block placed without a frame of its own, in a view with a frame), or its placement asks for
`ChildLayer::Above`. Active, live and in-place children are no exception. One placed with a frame
of its own (every workspace tab's editor) lies under its placer too. be-sdk-root
(`Children::layers`) and be-host's compositor (`HostChild::is_over_placer`) apply the rule, each
taking the child that takes the frame from the same rule (`framing` in each) that sizes it.

The two `framing`s differ in one way. The root's also waits until the child shows its screen
(`shows`): the root draws nothing of a child but its app's screen, so a placer whose child took
the frame before its app drew would show no chrome at all meanwhile. be-host draws the child's
place itself (`Kind::FrameChild`) from the moment it takes the frame, whether or not its app has
drawn yet, and be-host-runtime's `Instances` knows only the placer's app, not whether the child's
has drawn; so its `framing` hands the frame over as soon as the child is placed.

## Why

- The punch already orders an app's drawing against its children: nothing new in the protocol, no
  second surface, and the textures stay on the GPU.
- Feedback over a child is always the placer's own drawing, painted after the child's `Embed`, so
  it lies over the child wherever it is drawn. No list of chrome regions or feedback layers is
  needed.
- A child over its placer covers everything the placer draws there. This is the source of the
  layering bugs: be-host stacked every active or live child over its placer, so a tab dragged over
  an open editor showed its ghost under it.
- The children that must go over rarely hide feedback. A child taking the frame gives it back at
  any press outside it, and a drag starts with a press, so it is no longer over by the time
  the placer draws feedback for it. Two gaps remain: a drag that starts with no press in the
  window (a file dragged in from the system), and the first frame after a press, until the next
  settle; feedback drawn then lies under a child that took the frame. A child placed `Above` is translucent by its placer's own
  choice and is documented as not drawn over.

## Rejected

- An "over children" surface per view, a second screen the host composites above that view's
  children, for drag feedback to draw in. It is framework-agnostic, but each view would show two
  textures, beui would have to split one paint between them, and it only helps over children
  that go over their placer. As said above, those rarely meet feedback.
- A drag layer the root owns at the top. The feedback is the app's (a dock's ghost has the dock's
  look), so the app would still paint it on a screen of its own. That screen is an anchored view,
  which lies over everything the session shows, other apps' windows and the dock's floating
  windows included, and costs a window-sized root texture natively for as long as it shows.
- Children declaring which of their parts are chrome, so the placer could draw over the rest. It
  covers only the chrome of a child that takes the frame, not the drag feedback.
