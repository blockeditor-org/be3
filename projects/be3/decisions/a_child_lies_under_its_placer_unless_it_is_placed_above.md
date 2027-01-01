# A child lies under its placer unless it is placed above

Every host composites a placed child under its placer's own pixels, in the hole the placer cut
for it, so whatever the placer draws after the child covers it: a dock's ghost of where a carried
tab would land, a carried tool bar, a drop's highlight or insertion line, a toast, an overlay. A
child goes over its placer only where its placement asks for `ChildLayer::Above`. be-sdk-root
(`Children::layers`) applies the rule.

## Why

- The punch already orders an app's drawing against its children: nothing new in the protocol, no
  second surface, and the textures stay on the GPU.
- Feedback over a child is always the placer's own drawing, painted after the child's `Embed`, so
  it lies over the child wherever it is drawn. No list of chrome regions or feedback layers is
  needed.
- A child over its placer covers everything the placer draws there: a tab dragged over an open
  editor would show its ghost under it. A child placed `Above` is translucent by its placer's own
  choice and is documented as not drawn over.

## Rejected

- An "over children" surface per view, a second screen the host composites above that view's
  children, for drag feedback to draw in. It is framework-agnostic, but each view would show two
  textures, beui would have to split one paint between them, and it only helps over children
  that go over their placer, which those placed `Above` alone do.
- A drag layer the root owns at the top. The feedback is the app's (a dock's ghost has the dock's
  look), so the app would still paint it on a screen of its own. That screen is an anchored view,
  which lies over everything the session shows, other apps' windows and the dock's floating
  windows included.
- A child that takes over its placer's frame while it is edited, drawing its chrome over the
  placer's. It needs a press replayed into the child, cameras that match across apps and rules for
  whose bars show (projects/be3/decisions/an_embedded_block_is_a_preview.md).
