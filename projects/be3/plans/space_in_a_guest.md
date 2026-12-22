# Space in a guest

Depends on: none at the plan level; see each step.

Space (`beui-layer-space`, and `beui-layer-xr` for headsets) moves into a wasm guest of its own.
While it is on, it is the root and drives the compositor; neither the compositor nor any app
knows about VR. This is projects/be3/plans/host_as_platform_adapter.md's step 30, and the one home of Space's
design. Space keeps its fonts by moving: a guest links beui's wasm library like every app, and
the host's layer list is only textures, transforms, clips and opacity.

Space is a guest, rather than staying in the host, because XR apps will be guests too: what
Space needs from the host (panels' textures and the headset's images on the gpu, controller
poses as input, a pose latched just before the submit, composition layers, later multiview) is
what any XR guest needs, and Space is its first user.

be-host stopped offering Space (`BEUI_LAYERS=space`, the headset) when its own UI went
(be-host's `src/ui` and `src/compositor`), and Space keeps working in beui-demo meanwhile. This plan brings it back to be-host. Running today's
Space layer over be-host's root in the meantime was set aside: done well, it leans on the window
contract projects/be3/plans/beui_platforms_stand_alone.md builds, so it is this plan's work, not a stopgap.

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
  one contract with two providers, and the same contract as projects/be3/plans/beui_platforms_stand_alone.md,
  so a change to it reaches the host, Space and the native platforms at once. Each window the
  compositor opens becomes a panel. Over a desktop of displays the compositor opens only one
  window a display: a dock window popped out, a menu and a popover are layers it places over them
  (projects/be3/decisions/the_displays_are_one_space_with_one_router.md). Space asks it for windows of
  their own instead (step 1), so that each is a panel; drawing a window's layers apart in 3D is not
  planned. The simulator (Space in one ordinary window, with a mouse for a head) runs the
  same guest.
- **Pixels.** For each window the compositor opens, Space opens an offscreen window of the
  host's (projects/be3/guides/apps/runtime.md, `WindowPlacement::Offscreen`: the host composites an offscreen
  window's layer list into its texture and hands it back by handle) and answers the compositor
  with that window's id, so the ids the compositor uses are the host's own. The compositor
  returns its layer list for that window to the host, as for any window, since the host ran its
  frame, and Space draws the panel from the texture the host hands it. A panel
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
- WebXR is not part of this plan (projects/be3/plans/deferred/vr.md, M11).

No step is tested on a headset: the OpenXR code is compile-checked and reviewed, and behaviour is
tested headless through the simulator and a fake XR session on Linux.

## Steps

1. **Space as a root guest, in the simulator.** Space's guest serves the window interface of
   be3:root (the root opening OS and offscreen windows, projects/be3/guides/apps/runtime.md) to the
   compositor (be-root) as its own provider. be3:root gains a way for the root's host to ask for it,
   and while Space does, be-root opens each dock window popped out, menu and popover as a window
   (`WindowRole::Normal` and `Popup`) rather than a layer over its displays. It drives the compositor's frame as described above,
   places each of the compositor's windows as a panel from its offscreen window, and routes
   input with the router over a ray test. `render.rs` draws on be3:gpu, which reaches all it uses
   but what "What render.rs needs of the gpu" below lists. Done when: be-host runs Space over be-root in
   the simulator again (`BEUI_LAYERS=space` or its successor), with host tests in place of the
   Space host tests removed with be-host's own UI, and projects/be3/guides/beui/space.md says how.
   Its few async gpu calls (adapter and device requests, async pipelines) go through
   `be3:gpu/tickets` until
   projects/be3/plans/deferred/wasi_webgpu_async.md. Crates: a new Space guest crate, be-host,
   be-wasm-root-host.

   **What `render.rs` needs of the gpu.** Most of it a guest has already, through wasi:webgpu,
   which be-wasm-gpu-guest puts under the same `wgpu` calls:

   - MSAA: four-sample color and `Depth32Float` targets, pipelines of the same sample count, and
     a `resolve_target` in the pass. Only one resolved target per eye leaves the pass.
   - Mipmap generation: nothing in WebGPU makes mipmaps, natively or in a guest. `render.rs`
     draws each level from the one above it, in a pass of its own over a view of one level, and a
     guest can do the same.
   - Sampling panels: trilinear, 16 times anisotropic samplers, `textureSampleBias`, and views
     of another format (`view_formats`).
   - Uniform buffers written each frame, instanced strips, blending and depth comparison.

   What a guest cannot reach today:

   | What | Today | Where it would come from |
   |---|---|---|
   | A panel's pixels | Space paints each window's output into its own texture with beui-renderer-wgpu | the offscreen window's texture from the host, by `be3:gpu/host`: `import-texture` hands over a texture by id already, but only for pictures shared with every app. It needs one that follows a window's texture as it is resized and says when it changed. It has one level, so Space copies it into level 0 of a texture of its own and draws the rest |
   | The headset's images | beui-layer-xr hands over the views of the eyes' swapchain images | `be3:gpu/host`, in step 3: an eye's image as a texture the guest may draw to and resolve into. In the simulator the target is a surface, which it has |
   | Multiview | not used: each eye is a pass of its own into a swapchain of its own (projects/be3/plans/deferred/vr.md, "Multiview") | `be3:gpu/host`, when both eyes are drawn in one pass |

   Multiview is therefore no part of moving `render.rs`, and an optimization for headsets and XR
   apps after. In wgpu it takes a view mask on both the render pass and each pipeline drawn in
   it, `@builtin(view_index)` in the shader, `Features::MULTIVIEW`, and, to keep MSAA,
   `Features::MULTISAMPLE_ARRAY` for a two-layer target of four samples. All of it is native
   only, and WebGPU's descriptors have no field for the mask, so `be3:gpu/host` would have its own calls that
   begin such a pass and make such a pipeline from wasi:webgpu's descriptors and a mask, and a
   way to say the device has it.
2. **Chrome as beui UI.** Bars, buttons, titles, notices and cursor labels become styled
   components on Space's own offscreen windows, and `chrome.rs`, `notice.rs` and `cursor.rs`'s
   painted shapes and own `Context` go. Done when: paintings of the chrome under two themes, from
   the simulator. Depends on: step 1.
3. **Controllers in the shared vocabulary.** Controller poses and buttons, which are
   `be-lib-window-system`'s `controller` and `Event::Controller` already, reach the guest, and the
   host's OpenXR part (beui-layer-xr's frame loop, poses,
   swapchains and composition layers, without its `Layer`) feeds them to the Space guest and
   submits the layers it describes, compositing a composition layer's panel straight into its
   swapchain image. Done when: a test with a fake XR session drives a controller press onto a panel.
   Depends on: step 1. projects/be3/plans/beui_platforms_stand_alone.md step 8 (XR off the runner's layers)
   follows this. Crates: be-lib-window-system, beui-layer-xr (or its successor in the host), the
   Space guest.
4. **Late latching.** The host's pose buffers, the held submit, laser beams drawn from the
   latched pose and the compute pass that meets them with panels. Done when: a test with a fake XR
   session moves a pose between Space's frame and the submit and shows the beam drawn at the
   new pose. Also measured in the simulator and recorded here: the time from the frame's start to
   the final submit with the compositor and a text editor open, against a 90 Hz frame.
   Depends on: step 3.
5. **Remove the old layer.** beui-layer-space and the space half of beui-host-window go, with
   beui-demo's and be-host-wayland's tests that use it moved to the guest or dropped;
   projects/be3/guides/beui/space.md is rewritten for the guest. Depends on: steps 2 and 4.
