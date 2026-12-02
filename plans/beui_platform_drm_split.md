# beui-platform-drm in two halves

Depends on: plans/beui_platforms_stand_alone.md, step 2 (the platform contract turned around).

`beui-platform-drm` (6.5k lines) is the login session's display and input. It depends on
`beui-host` and the beui facade for:
- wgpu and Vulkan setup;
- reading textures back;
- drawing beui's cursors (`beui_core::drawn_cursor`, Lucide glyphs through beui's painter).

It also composites outputs, which it hosts as placed windows.

## Done means

- **A neutral half, a platform under plans/beui_platforms_stand_alone.md's contract, with no
  beui.** It covers:
  - KMS: connectors, modes, planes, page flips, swapchains and pacing;
  - outputs as windows;
  - rotation;
  - e-paper damage and waveform hints;
  - libinput-style input: pointing devices, keyboards and layouts, remaps, touch screens;
  - VT switching and the seat;
  - power and screens turning off;
  - recovering from device loss.
- **Cursors are images.** The neutral half shows a cursor image it is given, on a cursor plane or
  composited. The pictures of beui's icons are rasterized when beui is built, or handed over by
  the program, so the platform needs no fonts (decisions/our_own_cursors_where_we_draw_them.md).
- **The GPU device comes from the program's renderer side.** It is the device `be-host` creates
  (through OpenXR when a headset is on), handed to the platform for scanout, not opened by the
  platform through `beui-host`.
- **What composites outputs is the program's.** Today that is beui's runner; under
  plans/host_as_platform_adapter.md it is the host's layer-list pass.
- Screenshots and the display tests keep passing.
- `guides/beui/platforms.md` (Displays under beui-platform-drm) and
  `guides/desktop/login_session.md` describe the split.
