# A camera belongs to the app that pans and zooms

An editor whose content is a world to pan and zoom has a camera of its own, beui's `Camera`, moved by the `PanZoom` that shows the world (projects/be3/guides/pan_and_zoom.md). Neither the host, the root nor the app protocol knows of pan, zoom or a camera. What the editor frame does with it, the zoom actions, `ZoomBar` and keeping where the person moved it in the tab's view block, happens in be-sdk-beui, in the app.

A camera is a point of the world in the middle of its whole view and a scale, or its fit, followed until something moves it. So a window or a pane that moves carries its world, one that is resized keeps what was in the middle, and a bar that comes, goes or is carried over a view the person moved doesn't move it.

## Why

- A pan is drawn in the frame it is made in: no message to the root and back, and no other app's frame to match.
- A beui program with no host has the same camera, with the same gestures.
- An embedded block is a preview (projects/be3/decisions/an_embedded_block_is_a_preview.md), so no camera has to reach through an editor into another placed in it, which was what a host's camera was for.
- Where a person looks belongs to them, the device and the tab, as other view state does. The same block shown twice isn't moved in one by the other.

## Rejected

- The host's or the root's camera, which the editor asked for moves and which told it the part of its world to draw: it took a protocol, gestures routed ahead of the app, fits declared to the host, and corrections for each frame in which the app's layout and the root's view disagreed.
- Keeping what the clear part shows, not the whole view: each bar that folds or is carried would move the world.
- Holding Space to pan while the keyboard is in another app's view: Space would still act on what has the keyboard there (it toggles a focused row), and the root would need a rule for one app's key. The middle button and the hand tool pan whatever has the keyboard.
