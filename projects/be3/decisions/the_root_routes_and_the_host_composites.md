# The root routes input and the host composites, over a declared layer list

The root (be-root, or Space while it is on) routes every input event to the surface it is for,
with be-lib-input-router over the layer list it answers each frame. The host composites that
list and routes nothing itself. Each layer declares what routing needs (its hit area, gesture
area, press claims, whether it captures presses or takes focus, whether it is only to be looked at, its placer), so a host may
enforce a layer's declared areas itself where nothing else can: today only a cross-origin
iframe on the web, which the page places as a DOM element so the browser delivers its events.
A new input rule is added as data on the layer where it can be.

## Why

- The root decides which surfaces exist and how they stack, so only it can say which an event
  is for; routing written once in wasm behaves the same on every platform.
- Space routes rays in 3D in its own guest, so routing has to be possible in a guest.
- A cross-origin iframe can be neither routed into nor read back by any code of ours, native
  or wasm: only the browser can deliver its events. It cannot be drawn into a WebXR texture
  either, so it never meets Space's routing.
- On the web each app worker has its own GPU device, so no guest can sample another's surface
  without a copy each frame. Space gets the panels it shows as pictures the host
  composites the compositor's windows into (projects/be3/plans/space_in_a_guest.md).

## Rejected

- A native router in each host: a second implementation per platform, and still of no help
  for an iframe, whose events only the browser routes.
- The root compositing app surfaces: impossible on the web without a copy per frame, and a
  different compositing path natively than on the web.
