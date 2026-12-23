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

be-host runs Space so in the simulator (projects/be3/guides/beui/space.md, Under be-host), on
beui-layer-space's `Space`; what is left is the headset, and taking the old layer away.

## What Space is today

About 11k lines (18k with tests): beui-layer-space and beui-layer-xr. Space is a
`beui_runner::Layer` between the platform and the program, serving `WindowHosting::Any`. It
depends on beui-core, beui-view, beui-components-styled, beui-runner, beui-draw,
beui-renderer-wgpu and wgpu; beui-keyboard and beui-host are only its tests' dependencies.
beui-host-window stacks it (`Stacked::Space`), and be-host-wayland's tests use it.

| Part | Where it is | Where it goes |
|---|---|---|
| Panel bars, buttons and titles, notices, the cursor | `chrome.rs`, `notice.rs`, `cursor.rs`: beui components on `sheet.rs`'s surfaces | the guest |
| The on-screen keyboard | a window with the `Keyboard` role, which Space places as a panel | the guest |
| The 3D view | `render.rs`, `picture/scene.rs`, panels, head, laser, carry, contact, on wgpu | the guest, on be3:gpu |
| Windows as panels | `space.rs`, serving `WindowHosting::Any` | the guest, serving the compositor the window interface |
| OpenXR | beui-layer-xr: the frame loop, poses, swapchains, controllers, composition layers | the host |

## The design

- **Two roots, one window contract.** The compositor (be-root) is unchanged and still exports
  `frames` and `input`. Space (`be-space`) is a second root guest, which exports the same two and
  `paintings`. The host runs both, natively only, and serves Space alone `be3:root/compositor`:
  the compositor's windows as pictures, and what to ask of them. Everything else of `be3:root`
  (the lock, the stack, notices, statistics, drive's `synced`) stays between the host and the
  compositor. Any root that composites another's windows could use the interface: it has no word
  of panels, heads or 3D.
- **Neither waits for the other's apps.** A headset needs an image every 11 ms whatever the apps do. The
  host steps the compositor on its own pace, taking what its apps answered so far and never
  waiting for them, and Space draws every frame from the latest finished pictures. `set-windows`
  says what the compositor's windows should be (sizes, scales, focus) and `pictures(seen)`
  answers the latest once they differ from those seen; neither waits for a frame of the
  compositor's. While drive's clock is stopped the compositor draws its whole frame first and
  Space's follows, so each run is the same. Nor does Space wait for the compositor itself: it runs
  on a thread of its own (be-host-space), the simulator's as a headset's will, so a long step of
  the compositor's, or one that never ends, leaves Space drawing.
- **One queue, one lock.** OpenXR's runtime and wgpu use the same `VkQueue`, from two threads. The
  device beui-layer-xr opens for a headset takes one lock around each use of it, whoever submits
  (`beui-layer-xr/src/queue.rs`).
- **Pictures.** The host composites each of the compositor's windows into a texture, again only
  where it changed, and offers it to Space as an image (`be3:gpu/host`'s `import-texture`); a
  window that changed size gets a new image. The host draws the image's mipmaps as it draws the
  image, so Space samples it as it is, with no copy a panel, and distant text does not shimmer.
  Space answers its frame with one layer, its own surface. It never sees a layer list or an app's surface.
- **Input.** Space takes all of its window's input, ray-tests its panels for a window and a point,
  and hands the compositor the event in that window's pixels (`deliver`), as the host would: the
  compositor routes within the window. Space runs no router.
- **The lock** is enforced by the host, on the pictures and not on what Space shows. While the
  session is locked the host hands Space only pictures drawn with the lock screen and withdraws
  the rest, emptied, those Space imported before too, so a Space that goes on drawing them draws
  nothing. Input waits in the host until the first frame drawn locked. Not covered: a Space that
  copied a picture into a texture of its own, or presents an old surface of its own again, can
  still show the session as it was. Space is shipped with the host and does neither; a root the
  host does not trust would need its own surfaces held back while the session is locked.
- **Accessibility.** A panel's tree is placed by an affine fit of the panel on the screen, which is
  only approximate on a curved or steep one. An action reaches the exact node, by id.
- **Chrome is beui UI.** Bars, buttons, titles, notices and the cursor are styled components
  on surfaces of Space's own, placed in 3D as panels are.
- **The host's part: OpenXR**, as beui-layer-xr without its `Layer` wrapper: the frame loop and
  poses, swapchains, and submitting the quad, cylinder and projection layers Space describes. The
  host creates its device through OpenXR, which a headset requires, only when `BEUI_LAYERS=xr`
  is set. Poses come with the frame request, composition layers with its answer, and controllers
  as input events.
- **Late latching.** The host owns small buffers that Space's pipelines bind. For an XR frame it
  holds Space's final submit, writes the latest predicted poses into those buffers, then submits.
  Space draws laser beams in controller space from the latched pose, and finds where each beam
  meets a panel in a compute pass that reads the same buffer, so the beam's angle and length are
  both current. Deciding which panel a press goes to uses last frame's pose.
- **Multiview** is an optimization for headsets and XR apps, for later. In wgpu it takes a view
  mask on both the render pass and each pipeline drawn in it, `@builtin(view_index)` in the
  shader, `Features::MULTIVIEW`, and, to keep MSAA, `Features::MULTISAMPLE_ARRAY` for a two-layer
  target of four samples. All of it is native only, and WebGPU's descriptors have no field for the
  mask, so `be3:gpu/host` would have its own calls that begin such a pass and make such a pipeline
  from wasi:webgpu's descriptors and a mask, and a way to say the device has it.
- WebXR is not part of this plan (projects/be3/plans/deferred/vr.md, M11).

be-root opens windows only for displays, so its whole workspace is one panel with its popups in
it. Dock windows popped out and popups become panels once be-root opens windows for them
(projects/be3/plans/host_as_platform_adapter.md).

No step is tested on a headset: the OpenXR code is compile-checked and reviewed, and behaviour is
tested headless through the simulator and a fake XR session on Linux.

Still to measure on a real GPU (step 1 was measured on lavapipe, whose times say nothing of one),
in release at three panels of 1100 × 720 and one of 2560 × 1440, each drawn anew every frame:
what drawing a window's picture (`Image::draw` in be-host's `root/space.rs`) and its mipmaps take,
apart, by timestamp queries. Over 1 ms a frame together at 90 Hz, draw the mipmaps of only the
changed area first. Space's own frame took 0.6 ms of CPU at one to three panels.

## Steps

3. **Controllers in the shared vocabulary.** Controller poses and buttons, which are
   `be-lib-window-system`'s `controller` and `Event::Controller` already, reach the guest, and the
   host's OpenXR part (beui-layer-xr's frame loop, poses,
   swapchains and composition layers, without its `Layer`) feeds them to the Space guest and
   submits the layers it describes, compositing a composition layer's panel straight into its
   swapchain image. `xrWaitFrame` paces be-host-space's thread as a window's refresh does now
   (`Pace`). Done when: a test with a fake XR session drives a controller press onto a panel.
   projects/be3/plans/beui_platforms_stand_alone.md step 8 (XR off the runner's layers)
   follows this. Crates: be-lib-window-system, beui-layer-xr (or its successor in the host), the
   Space guest.

   The one thing `render.rs` needs of the gpu that a guest cannot reach yet is the headset's
   images: `be3:gpu/host` gives an eye's swapchain image as a texture the guest may draw to and
   resolve into. Each eye stays a pass of its own.
4. **Late latching.** The host's pose buffers, the held submit, laser beams drawn from the
   latched pose and the compute pass that meets them with panels. Done when: a test with a fake XR
   session moves a pose between Space's frame and the submit and shows the beam drawn at the
   new pose. Also measured in the simulator and recorded here: the time from the frame's start to
   the final submit with the compositor and a text editor open, against a 90 Hz frame.
   Depends on: step 3.
5. **Remove the old layer.** beui-layer-space and the space half of beui-host-window go, among it
   `RunOptions::shows_space`, which keeps the layer out where be-host runs the guest, and
   `asked_for_space`, by which be-host reads `BEUI_LAYERS` (be-host then reads it itself), with
   beui-demo's and be-host-wayland's tests that use it moved to the guest or dropped;
   projects/be3/guides/beui/space.md is rewritten for the guest. Depends on: step 4.
