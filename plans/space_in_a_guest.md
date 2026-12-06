# Space in a guest

Depends on: none at the plan level; see each step.

Space (`beui-layer-space`, and `beui-layer-xr` for headsets) moves into a wasm guest of its own.
While it is on, it is the root and drives the compositor; neither the compositor nor any app
knows about VR. This is plans/host_as_platform_adapter.md's step 6, and the one home of Space's
design. Space keeps its fonts by moving: a guest links beui's wasm library like every app, and
the host's layer list is only textures, transforms, clips and opacity.

be-host stops offering Space (`BEUI_LAYERS=space`, the headset) when its own UI goes
(plans/host_as_platform_adapter.md: be-host's `src/ui` and `src/compositor` are deleted), and
Space keeps working in beui-demo meanwhile. This plan brings it back to be-host. Running today's
Space layer over be-host's root in the meantime was set aside: done well, it leans on the window
contract plans/beui_platforms_stand_alone.md builds, so it is this plan's work, not a stopgap.

## What Space is today

About 11k lines (18k with tests): beui-layer-space and beui-layer-xr. Space is a
`beui_runner::Layer` between the platform and the program, serving `WindowHosting::Any`. It
depends on beui-core, beui-runner, beui-draw, beui-text-layout, beui-font-skrifa,
beui-renderer-wgpu and wgpu; beui-components-styled, beui-keyboard and beui-host are only its
tests' dependencies. beui-host-window stacks it (`Stacked::Space`), and be-host-wayland's tests
use it.

| Part | Where it is | Where it goes |
|---|---|---|
| Panel bars, buttons and titles, notices, cursor labels | `chrome.rs`, `notice.rs`, `cursor.rs`: shapes painted directly, with text laid out by a beui `Context`; `cursor.rs` builds its own `Context` over the bundled fonts | the guest, as beui UI |
| The on-screen keyboard | a window with the `Keyboard` role, which Space places as a panel | the guest |
| The 3D view | `render.rs`, `picture/scene.rs`, panels, head, laser, carry, contact, on wgpu | the guest, on be3:gpu |
| Windows as panels | `space.rs`, serving `WindowHosting::Any` | the guest, serving the compositor the window interface |
| OpenXR | beui-layer-xr: the frame loop, poses, swapchains, controllers, composition layers | the host |

## The design

- **Driving the compositor.** Space and the compositor are two instances, and the host runs both
  on its frame thread. Space's frame asks for the compositor's frame through an import, an async
  op like any other, and returns `Pending` naming it. The host then calls the compositor's
  resumable frame export, which may itself return `Pending` while it waits for its children, and
  calls it again as they answer. When the compositor finishes, the host resumes Space's frame
  with the result. All of it happens within one host frame, so a compositor change reaches the
  headset in the frame that made it.
- **Windows.** Space serves the compositor the same window interface the host serves the root,
  one contract with two providers, and the same contract as plans/beui_platforms_stand_alone.md,
  so a change to it reaches the host, Space and the native platforms at once. Each window the
  compositor opens becomes a panel, and a dock tab popped out becomes a panel rather than an OS
  window. Menus and popovers are windows of their own already (roles `Popup` and `Keyboard`,
  guides/beui/space.md), so they are panels of their own; drawing a window's layers apart in 3D
  is not planned. The simulator (Space in one ordinary window, with a mouse for a head) runs the
  same guest.
- **Pixels.** For each window the compositor opens, Space opens an offscreen window of the
  host's and answers the compositor with that window's id, so the ids the compositor uses are the
  host's own. The compositor returns its layer list for that window to the host, as for any
  window, since the host ran its frame. The host composites the list into the panel's texture,
  only when it has damage, and hands Space the texture by handle on the host's device. A panel
  the headset shows as a composition layer is composited straight into that layer's swapchain
  image, so nothing is drawn twice. Space draws the other panels into the eye buffer from their
  textures, with mipmaps, so distant text does not shimmer. Only the host composites app
  surfaces: Space never reads an app's surface itself.
- **Chrome is beui UI.** Bars, buttons, titles, notices and cursor labels are styled components
  on small offscreen windows of Space's own, placed in 3D as panels are. They get the theme,
  accessibility and mipmaps like any panel, and Space keeps no painted shapes of its own.
- **Input.** Space's window takes all input, with the headset's controllers. Space ray-tests its
  panels for a window and a point, runs the forwarding router (`be-lib-input-router`) with a 2D
  test over that window's layer list, and has the host deliver each event to the surface it picks.
  Controller poses and buttons are input in the shared vocabulary (`be-lib-ui-types`), not
  beui-runner's `Incoming::Controller`. Text comes from beui's on-screen keyboard, since the OS
  input method cannot show in a headset.
- **The host's part: OpenXR**, as beui-layer-xr without its `Layer` wrapper: the frame loop and
  poses, swapchains, and submitting the quad, cylinder and projection layers Space describes. The
  host creates its device through OpenXR, which a headset requires, only when `BEUI_LAYERS=xr`
  is set.
- **Late latching.** The host owns small buffers that Space's pipelines bind. For an XR frame it
  holds Space's final submit, writes the latest predicted poses into those buffers, then submits.
  Space draws laser beams in controller space from the latched pose, and finds where each beam
  meets a panel in a compute pass that reads the same buffer, so the beam's angle and length are
  both current. Deciding which panel a press goes to uses last frame's pose.
- WebXR is not part of this plan (plans/deferred/vr.md, M11).

No step is tested on a headset: the OpenXR code is compile-checked and reviewed, and behaviour is
tested headless through the simulator and a fake XR session on Linux.

## Steps

1. **The root opens windows.** be3:root's frame names windows by id rather than the host's one
   window (`FrameRequest::window`), and the root opens, sizes and closes OS windows with
   `WindowRequests` and hears `WindowReports`, as the layer list already names windows. Done: a
   root test opens a second window, draws a layer list into it and closes it, natively.
   Depends on: plans/beui_platforms_stand_alone.md, steps 1 and 2 (the window vocabulary in the
   API crate, and the platform turned around), so the root's window interface is that contract.
   Crates: be-wasm-root-api, be-wasm-root-host, be-sdk-root, be-host.
2. **Offscreen windows.** The root may open a window the host composites into a texture (only
   when it has damage) and hands back by handle on the host's device, rather than onto a screen.
   Done: a root test opens one, draws an app's surface into it and reads the texture back.
   Depends on: step 1. Crates: be-wasm-root-api, be-wasm-root-host, be-host.
3. **Space as a root guest, in the simulator.** Space's guest serves the window interface of
   step 1 to the compositor (be-root) as its own provider, drives the compositor's frame as
   described above, places each of the compositor's windows as a panel from its offscreen
   window, and routes input with the router over a ray test. `render.rs` draws on be3:gpu: list
   what it uses (mipmap generation, MSAA, multiview) and make each available through
   wasi:webgpu or replace it. Done: be-host runs Space over be-root in the simulator again
   (`BEUI_LAYERS=space` or its successor), with host tests in place of the Space host tests
   removed with be-host's own UI, and guides/beui/space.md says how. Depends on: step 2, and
   plans/be3_gpu_is_wasi_webgpu.md step 1 (guests bind wasi:webgpu through wit-bindgen, async
   included), so the 3D view is written once against the final calls. Crates: a new Space guest
   crate, be-host, be-wasm-root-host.
4. **Chrome as beui UI.** Bars, buttons, titles, notices and cursor labels become styled
   components on Space's own offscreen windows, and `chrome.rs`, `notice.rs` and `cursor.rs`'s
   painted shapes and own `Context` go. Done: paintings of the chrome under two themes, from
   the simulator. Depends on: step 3.
5. **Controllers in the shared vocabulary.** Controller poses and buttons join
   `be-lib-ui-types`' input, and the host's OpenXR part (beui-layer-xr's frame loop, poses,
   swapchains and composition layers, without its `Layer`) feeds them to the Space guest and
   submits the layers it describes, compositing a composition layer's panel straight into its
   swapchain image. Done: a test with a fake XR session drives a controller press onto a panel.
   Depends on: step 3, and plans/beui_platforms_stand_alone.md's Layers step (XR's controllers
   join the input vocabulary), which this may do. Crates: be-lib-ui-types, beui-layer-xr (or its
   successor in the host), the Space guest.
6. **Late latching.** The host's pose buffers, the held submit, laser beams drawn from the
   latched pose and the compute pass that meets them with panels. Done: a test with a fake XR
   session moves a pose between Space's frame and the submit and shows the beam drawn at the
   new pose. Also measured in the simulator and recorded here: the time from the frame's start to
   the final submit with the compositor and a text editor open, against a 90 Hz frame.
   Depends on: step 5.
7. **Remove the old layer.** beui-layer-space and the space half of beui-host-window go, with
   beui-demo's and be-host-wayland's tests that use it moved to the guest or dropped;
   guides/beui/space.md is rewritten for the guest. Depends on: steps 4 and 6.
