# beui-platform-drm without beui

Depends on: none at the plan level; see each step.

`beui-platform-drm` (about 9k lines, 6k without tests) is the login session's display and
input. It depends on `beui`, `beui-core`, `beui-host` and `beui-runner` for:
- device loss (`beui_host::native::Lost`, which the program hands over with the device it opens
  for the displays, `OpensDevice`) and beui's renderer `Resources` (`gpu.rs`);
- drawing beui's cursors (`cursors.rs`: `beui_core::drawn_cursor`'s icons, rendered with beui's
  renderer at the displays' scale);
- compositing outputs, which it hosts as placed windows, with beui's renderer (`outputs.rs`,
  `screen.rs`).

## Done means

- **A platform under projects/be3/plans/beui_platforms_stand_alone.md's contract, with no beui.** It
  depends on `be-lib-window-system` and its OS bindings only, and covers:
  - KMS: connectors, modes, planes, page flips, swapchains and pacing;
  - outputs as windows;
  - rotation;
  - e-paper damage and waveform hints;
  - libinput-style input: pointing devices, keyboards and layouts, remaps, touch screens;
  - VT switching and the seat;
  - power and screens turning off;
  - recovering from device loss.
- **Cursors are images the program hands over.** The platform shows a cursor image and hotspot
  it is given, on a cursor plane or composited, as it already shows a client's cursor
  (`Look::Client` in `outputs.rs`). The program rasterizes `drawn_cursor`'s icons at the scale
  it draws at and hands them over, so the cursor keeps beui's look at every scale
  (projects/be3/decisions/our_own_cursors_where_we_draw_them.md) and the platform needs no fonts. Nothing is
  rasterized when beui is built.
- **The GPU device comes from the program's renderer side.** It is the device `be-host` creates
  (through OpenXR when a headset is on), handed to the platform for scanout, not opened by the
  platform through `beui-host`.
- **The host composites outputs.** Each output is a window to the program, and what is drawn in
  it is the host's layer-list pass (projects/be3/plans/host_as_platform_adapter.md, "The layer list": a wgpu
  pass in the host draws the layers), drawing into the output's swapchain image. The platform
  composites nothing but the cursor.
- Screenshots and the display tests keep passing.
- `projects/be3/guides/beui/platforms.md` (Displays under beui-platform-drm) and
  `projects/be3/guides/desktop/login_session.md` describe the split.

Everything here is tested on Linux: the display tests run without a display, and nothing needs
real hardware.

## Steps

1. **Cursors handed over.** The contract's cursor request carries an image and hotspot
   (`PlatformHandle`), beside the `CursorIcon` platforms with system cursors take. beui's runner
   rasterizes `drawn_cursor`'s icons at the output's scale and hands them over when the icon or
   the scale changes; `cursors.rs` keeps only showing images, through the path `Look::Client`
   uses, and `gpu.rs` holds beui's renderer `Resources` no more. The cursor tests (`every_cursor_shows_on_light_and_dark` and the rest) move to the
   runner or test the handed image. Touches beui-platform-drm, beui-runner,
   `be-lib-window-system`. Depends on: projects/be3/plans/beui_platforms_stand_alone.md step 2.
3. **Outputs composited by the host's layer-list pass.** The platform hands each output's
   swapchain image to the program as the window's surface, and be-host's layer-list pass draws
   that window's layers into it, with the rotation and e-paper damage the platform reports;
   `outputs.rs` and `screen.rs` stop drawing placed windows with beui's renderer, and `gpu.rs`
   keeps beui's renderer `Resources` only for the cursors (step 1). Its check found the root has
   the host's one window: it lists layers only for the main window, which is all be-host's
   layer-list pass draws (`root/window.rs`'s `show`), so a display past the first shows nothing
   of it under the root.
   Depends on: projects/be3/plans/host_as_platform_adapter.md step 23 (a window per display).
4. **The platform runs an `App`.** `Platform::run` takes an `App`, and the loss signal the program hands over with the device (`OpensDevice`) is a type of the contract's, not beui's `Lost`; input, outputs, pacing, VT
   switching and power report through the contract, and the crate drops `beui`, `beui-core`,
   `beui-host`, `beui-runner` and `beui-types`. Depends on: steps 1 and 3;
   projects/be3/plans/beui_platforms_stand_alone.md step 2.
5. **Guides.** `projects/be3/guides/beui/platforms.md` and `projects/be3/guides/desktop/login_session.md`. Depends on:
   step 4.
