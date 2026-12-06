# Space in a guest

Depends on: plans/host_as_platform_adapter.md through step 5. This is its step 6, in detail.

Space and headsets are described in plans/host_as_platform_adapter.md (Space and headsets, The
GPU). This plan is what moving today's code takes. Space keeps its fonts by moving: a guest links
beui's wasm library like every app, and the host's layer list is only textures, transforms,
clips and opacity.

## What Space is today

be-host stops offering Space when its own UI goes (plans/host_as_platform_adapter.md, 4g7g2):
Space never ran over the root, and it stays in beui-demo meanwhile. This plan brings it back to
be-host. Running today's Space layer over be-host's root in the meantime was considered and set
aside: done well, it leans on the window contract plans/beui_platforms_stand_alone.md builds, so
it is this plan's work rather than a stopgap.

`beui-layer-space` and `beui-layer-xr`, about 11k lines. Space is a `beui_runner::Layer` between
the platform and the program, with `WindowHosting::Any`. It depends on beui-components-styled,
beui-keyboard, beui-font-skrifa, beui-renderer-wgpu and beui-host.

| Part | Where it is | Where it goes |
|---|---|---|
| Panel bars, buttons and titles, notices, cursor labels | `chrome.rs`, `notice.rs`, `cursor.rs`: shapes painted directly, with text laid out by a beui `Context`; `cursor.rs` builds its own `Context` over the bundled fonts | the guest |
| The on-screen keyboard | a beui-keyboard document in a window with the `Keyboard` role | the guest |
| The 3D view | `render.rs`, `picture/scene.rs`, panels, head, laser, carry, contact, on wgpu | the guest, on the GPU proxy |
| Windows as panels | `space.rs`, serving `WindowHosting::Any` | the guest, serving the compositor the window interface |
| OpenXR | beui-layer-xr: the frame loop, poses, swapchains, controllers, composition layers | the host |

## Done means

- **Space serves the window interface, not beui's `Layer`.** The window interface the host serves
  the root guest is also what Space serves the compositor, one contract with two providers. The
  same contract as plans/beui_platforms_stand_alone.md, so a change to it reaches the host, Space
  and the native platforms at once.
- **Space's chrome is beui UI.** Bars, buttons, titles, notices and cursor labels are styled
  components on small offscreen windows, placed in 3D as panels are. They get the theme,
  accessibility and mipmaps like any panel, and Space keeps no painted shapes of its own.
- **`render.rs` runs on the GPU proxy** (plans/be3_gpu_is_wasi_webgpu.md). What it uses (mipmap
  generation, MSAA, multiview if a headset path needs it) is listed, and each is available
  through the proxy or replaced. Composition-layer swapchain images and composited window
  textures reach the guest by handle.
- **Controller poses and buttons are input in the shared vocabulary** (`be-lib-ui-types`), not
  beui-runner's `Incoming::Controller`. Laser beams use the late-latched poses the host writes
  (the host plan's The GPU).
- **The simulator** (Space in an ordinary window, with a mouse for a head) runs the same guest.
- **Measured:** the time from the XR frame's start to the final submit with the compositor and a
  text editor open, within a 90 Hz frame; recorded here.
- **Removed:** beui-layer-space and the space half of beui-host-window. Rewritten:
  `guides/beui/space.md`.
