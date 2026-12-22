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

- **Two roots, one window contract.** The compositor (be-root) is unchanged and still exports
  `frames` and `input`. Space (`be-space`) is a second root guest, which exports the same two and
  `paintings`. The host runs both, natively only, and serves Space alone `be3:root/compositor`:
  the compositor's windows as pictures, and what to ask of them. Everything else of `be3:root`
  (the lock, the stack, notices, statistics, drive's `synced`) stays between the host and the
  compositor. Any root that composites another's windows could use the interface: it has no word
  of panels, heads or 3D.
- **Neither waits for the other.** A headset needs an image every 11 ms whatever the apps do. The
  host steps the compositor on its own pace, taking what its apps answered so far and never
  waiting for them, and Space draws every frame from the latest finished pictures. `set-windows`
  says what the compositor's windows should be (sizes, scales, focus) and `pictures(seen)`
  answers the latest once they differ from those seen; neither waits for a frame of the
  compositor's. While frames are stepped one by one (a paced test run, drive's stopped clock)
  the compositor draws its whole frame first and Space's follows, so each run is the same.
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
  the rest, those Space imported before too, so a crashed or wrong Space has nothing to show.
  Input waits in the host until the first frame drawn locked.
- **Accessibility.** A panel's tree is placed by an affine fit of the panel on the screen, which is
  only approximate on a curved or steep one. An action reaches the exact node, by id.
- **Chrome is beui UI.** Bars, buttons, titles, notices and cursor labels are styled components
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
- WebXR is not part of this plan (projects/be3/plans/deferred/vr.md, M11).

be-root opens windows only for displays, so its whole workspace is one panel with its popups in
it. Dock windows popped out and popups become panels once be-root opens windows for them
(projects/be3/plans/host_as_platform_adapter.md).

No step is tested on a headset: the OpenXR code is compile-checked and reviewed, and behaviour is
tested headless through the simulator and a fake XR session on Linux.

## Steps

1. **Space as a root guest, in the simulator.** `be3:root/compositor`, which be-wasm-root-host
   serves the root it is told composites another; be-host running both roots under
   `BEUI_LAYERS=space`; and the `be-space` crate, which runs beui-layer-space's `Space` over the
   interface. Done when: be-host runs Space over be-root in the simulator again, with host tests
   of input through a panel, several panels (be-wasm-root-testing's root, which opens windows)
   and the lock against a root that goes on drawing an old image; projects/be3/guides/beui/space.md
   says how; and the frame time of the two roots is measured at 2 and 3 panels. Crates: be-space,
   be-wasm-root-api, be-wasm-root-host, be-host, beui-layer-space.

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
   | A panel's pixels | Space paints each window's output into its own texture with beui-renderer-wgpu | the host, which composites the compositor's windows and offers each as an image with its mipmaps (`compositor.pictures`, `be3:gpu/host`'s `import-texture`), in step 1 |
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
   components on surfaces of Space's own, and `chrome.rs`, `notice.rs` and `cursor.rs`'s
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
