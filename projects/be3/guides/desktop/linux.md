# The Linux host

On Linux be-host hosts the desktop (projects/be3/guides/desktop.md) as a Wayland compositor, be-host-wayland,
with Xwayland for X11 programs. It runs two ways:

- In a window or headless: `be-host --desktop`, or `./scripts/buck run //projects/be3/crates/be-host:dev --
  --desktop`. Programs open inside the shell; what needs the displays and input devices themselves
  (display modes, pointer settings, power actions other than Lock, remaps) is absent.
- As a login session: `BEUI_PLATFORM=drm be-host --desktop` runs on the displays and input devices
  through `beui-platform-drm`, from a virtual terminal with no other display server.
  `--install-login-session` installs it for display managers. Without `--desktop` it runs the
  workspace shell on the displays: log, logind, power, lock screen and panic handling still work,
  but there are no program windows, notifications or tray. be-host refuses `drm` on other systems
  (`src/arguments.rs`). projects/be3/guides/pinenote.md covers an e-paper tablet.

Without `--desktop` be-host runs no Wayland server or Xwayland at all.

The parts:

- projects/be3/guides/desktop/wayland.md: the compositor: program windows, input, the keyboard and on-screen
  keyboard, cursors, frame pacing, X11 programs, clipboard and drag and drop.
- projects/be3/guides/desktop/login_session.md: running on the displays: installing, the log, panics, screens
  turning off, switching terminals, power and logging out, the lock screen, rotation and pointing
  devices, input remaps.
- projects/be3/guides/desktop/linux_services.md: the D-Bus services: notifications, the tray, media and hardware
  keys, Wi-Fi.

## Where the code is

- `projects/be3/crates/be-host-wayland`: the compositor (smithay). `Compositor` is its face to be-host;
  `state.rs` the protocol handlers; `windows.rs` the window list (`Windows`, `WindowInfo`) and
  what the host does with each window (`place`, `picture`, `deliver`); `compositor/clipboard.rs` the clipboard; `xwayland.rs` the X11 window manager.
- `projects/be3/crates/be-host-programs`: the `.desktop` entries, how to run them and their icons,
  which the compositor, the desktop host and the D-Bus services read.
- `projects/be3/crates/be-host-desktop`: `desktop_host/linux.rs` implements `DesktopHost` over the compositor;
  `programs.rs` lists, launches and runs the programs installed; `remap/linux.rs` holds the input
  remapper.
- `projects/be3/crates/be-host-services`: everything on D-Bus (projects/be3/guides/desktop/linux_services.md).
- `projects/be3/crates/be-host`: `src/host_platform.rs` keeps the desktop's host, programs and remapper;
  `src/root/window.rs` draws program windows among the root's surfaces;
  `src/login_session/` is install, logind, power, sleep and the lock;
  `src/display/` the displays.
- `projects/be3/crates/beui-platform-drm`: the DRM/KMS and libinput platform (projects/be3/guides/beui/platforms.md).

## Displays

In a login session `beui-platform-drm` shows one window per display (projects/be3/guides/beui/platforms.md,
Displays under beui-platform-drm), which be-host reads from the platform's `Displays` handle
(`display/linux.rs`). Test ids repeat across display windows, so drive them with
`drive click ID in WINDOW`. In a window there is one display, be-host's window; headless too, unless
`BEUI_HEADLESS_DISPLAYS` gives several (projects/be3/guides/running/drive.md).

**Scale.** Each display's scale is the one chosen in Settings > Display
(`DisplaySettings::screen_scale_percents`, keyed by `HostDisplay::id` like its mode and rotation, handed to
the platform as `DisplaySetup::scale`), else `HostDisplay::default_scale`, from its pixel density
(beui-platform-drm's `density.rs`), times the "Scale" of every device (`DisplayControl::set_zoom`),
so the shell, the arrangement and the programs' windows are all in the same points. Where the
platform sets up no displays (in a window on any desktop, on the web, on Android), be-host has one
window and sets that setting as its `Context::set_zoom_factor`; headless with several displays
ignores it.

**Arrangement.** With several displays, Settings > Display arranges them (`display/arrangement.rs`
in be-app-settings; `touching::settle` snaps them edge to edge) and sets each display's use (part of
the desktop, a mirror, or off) and the main display. These are kept per device and reach the
platform as each `DisplaySetup`'s `used` and `position` and `DisplayConfig::main`. A changed main display or use must be
kept like a new mode (`display/guard.rs`), or it reverts. The area draws the arrangement through a
canvas camera fitted to the displays; from a display's lift until the carry ends it fits the
displays and every place that display can be let go (`carry_places`), so a display carried past the
first fit (below another) is drawn whole and, from the lift on, nothing under the pointer moves
while it is carried. The carried tile, drawn smaller at that fit, keeps the fraction of it that was
grabbed under the pointer (the board measures a carry's source at each point, `Carry::lifted_from`),
and snaps and settles by the rect it is drawn at. That refit comes after the layout the places are
read from, so their rests are in desktop pixels, relative to a zoomed canvas item, and the board
reads them through the camera as it is at each point.

**Outputs.** be-host-wayland advertises one `wl_output` per display at its desktop position
(`Compositor::set_monitors`, `heads.rs`), with one mode and its scale rounded up for integer-scale
programs. Each window enters the output it mostly covers, and its preferred buffer scale and
`wp_fractional_scale_v1` scale follow it, so a program with fractional scaling and viewporter draws
exactly the pixels it is shown at. Xwayland binds the same outputs, so X coordinates are desktop
coordinates.

**Event loop.** In a login session the compositor's sources are inserted into the platform's
calloop loop (`beui_platform_drm::Loop`, `Compositor::join_loop`) and wake beui. Elsewhere the
platform's loop takes no file descriptors, so the "wayland watch" thread (`Server::watch`) polls
them.

## Files opened in programs

No block opens in a program: be-host's former UI's program sessions (a block's plain file written out,
the program launched on it, its window bound to the view, saves taken back) were deleted, and
building them again through the root is projects/be3/plans/deferred/blocks_in_programs.md.
