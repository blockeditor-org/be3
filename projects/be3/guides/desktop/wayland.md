# The Wayland compositor

Under `--desktop` on Linux be-host is a Wayland compositor, `projects/be3/crates/be-host-wayland` (built on
smithay), with Xwayland for X11 programs (projects/be3/guides/desktop/linux.md). This guide is how a program's
windows, input and data move between the compositor and be-host. What the shell does with the
windows is projects/be3/guides/desktop.md.

## Running programs

The socket is `wayland-<n>` in `XDG_RUNTIME_DIR`, or in a private directory when that is unset (as
under `:dev`; `runtime_dir.rs`). Programs started by the compositor get `Compositor::environment`:
`XDG_RUNTIME_DIR`, `WAYLAND_DISPLAY`, `DISPLAY` for Xwayland and `DCONF_PROFILE`
(`gtk_settings.rs`, which hides GTK's window buttons, since the window's frame already has
them). In a login session all of these also go to D-Bus's activation environment and systemd's
user manager (be-host's `src/login_session/environment.rs`).

The Apps panel lists the `.desktop` programs of the XDG data dirs (be-host-programs
reads them and their icons; `be_host_programs::load_icon` reads PNG, SVG and XPM) and runs one, or a typed
command, through `programs::request(ProgramAction)`. Against a driven be-host:

    drive exec foot            # runs foot inside it
    eval "$(drive env)"        # the same variables in a shell, for wl-paste and the like

`weston-simple-shm` (package `weston`) and `foot` are small clients to try. `kill -STOP` on a
client freezes it, to see "not responding"; `kill -CONT` brings it back.

## Windows

`Windows` (`windows.rs`) is the window list, `WindowInfo` what is known of each. The compositor
draws none: be-host, whose root places program windows as layers, says where each shows
(`Windows::place`), composites its pictures (`picture`) and hands it what the root's router found
is for it (`deliver`; projects/be3/guides/desktop.md, Drawing). X11 toplevels are the same: `ClientWindow` holds a smithay
`desktop::Window` that is either an xdg toplevel or an `X11Surface`, so everything below applies to
both unless it says otherwise.

**Size.** A window is configured to the size it is placed at, always, with the tiled states.
The dock decides sizes; there is no negotiation. Until first placed it is configured 0×0 so it
picks its own size: `WindowInfo::size` is the size it last chose itself (a commit not answering a
size the compositor asked for), which becomes the window child's `intrinsic` and the listing's
`host-window.size`, so a new window's tab opens at it. A commit with a side under
`PLACEHOLDER_SIDE` (`state.rs`, a placeholder buffer such as a 1×1) is no pick, and the listing
drops a size under the window's own min size (`set_min_size`/`set_max_size`, X11
`WM_NORMAL_HINTS`, both in `WindowInfo`); such a window opens at a default size. Maximize is not
offered in `wm_capabilities`, since the dock owns the size, but a request is answered with the
maximized state and listed (`host-window.maximized`), and a window that asked before it was
listed opens snapped to fill its area. Firefox does: it asks to be maximized, then commits GTK's
148×200 default, under its own 500×120 min size, before it is configured.

**Drawing.** A picture (`render.rs`) shows a window's last buffer top-left at its own size, never
stretched, until the client commits the new size
(`a_resized_window_shows_unscaled_until_it_commits_the_new_size`); the host clips it. A self-committing surface
that changes only its viewport keeps its old view (`held_view.rs`).

**Lifecycle.**

- A toplevel that commits with no buffer leaves the list until it maps again
  (`ServerEvent::Unmapped`).
- A window placed nowhere (its tab hidden) is told it is
  suspended: xdg `suspended` (`xdg_wm_base` v6) or `_NET_WM_STATE_HIDDEN` (`Windows::suspended`).
- Minimizing (`set_minimized`, X11 iconify) counts up `Windows::minimized`; `show_window_menu`
  becomes the child's `menu-asked`; `xdg_system_bell_v1` counts up `Windows::rung`.
- `xdg_activation_v1` (`activation.rs`) bumps the window's `raised` through `Windows::activate`;
  programs the compositor starts get a token as `XDG_ACTIVATION_TOKEN` and `DESKTOP_STARTUP_ID`.
- The compositor pings a client when its window is clicked, typed into, focused or asked to close;
  no answer within `PING_TIMEOUT` (`state.rs`) is "not responding". Closing such a window still
  only asks it; closing it again, before it answers a ping and once the notice was up for
  `NOTICE_READ` (a double click ends nothing), kills the process if the compositor launched it, and
  disconnects the client. X11 windows have no ping.

**Focus.** The root's router says which window has the keyboard (`Input::Focus`, which `deliver`
takes out); a window placed nowhere loses it. For X11 `focus::KeyboardFocus` also sets the X input focus.

**Parents and dialogs.** `xdg_toplevel.set_parent`, an X11 `WM_TRANSIENT_FOR`, and `xdg-foreign`
v2 (a portal's file chooser) give a window a parent; `State::parent` reports the nearest shown
ancestor. `xdg-dialog-v1` (`dialog.rs`) or `_NET_WM_STATE_MODAL` sets `WindowInfo::modal`, and
`Windows::blocked_by` sends the parent's keyboard to its innermost modal dialog and drops the
parent's pointer input.

**Popups** (xdg-popup, X11 override-redirect windows) are fitted to the monitor their window is
mostly on and shown over every window (`ShownSurface::popup`), so a menu can pass its window's edge.
A grabbing popup holds the keyboard until dismissed; on destroy the keyboard returns to the parent
before the client's next request is answered (`XdgShellHandler::grab` explains why). An X11
override-redirect window is a layer of the toplevel it belongs to (`WM_TRANSIENT_FOR`, else the
window under the pointer or with the keyboard).

**Moving and resizing from the program.** `xdg_toplevel.move`/`resize` (X11
`_NET_WM_MOVERESIZE`) are honoured only while the press they name is still held
(`ServerEvent::Grabbed`), and counted (`Windows::grab`), which reaches the root as
`window-state.grab-asked`. While the window holds a primary press, of the mouse, a finger or the pen, the
root tells its placer what for (`surface-event.child-grabbed`) and hands it the press
(be-lib-input-router's `hand_over`), which ends cancelled in the program; the dock the window's tab
is in goes on with it (`DockTabControl::carry_window`). A docked window stays where it is.

**Icons and names.** `xdg-toplevel-icon-v1` gives the tab's icon (pixels shrunk to 64, or a theme
name). Without one, be-host-desktop's `linux.rs` uses the desktop entry the window was launched
from, else the one its app id or `WM_CLASS` names (`Entries::of_window`, also matching
`StartupWMClass`), among the entries the programs' list read last: `LinuxPrograms::adopted` sets
them in a signal `known` reads, so each scan (at start, and as the Apps panel opens) renames a
window whose entry was installed or renamed since. A window that opens before the first scan lands is
named from its app id until then. An X11 `_NET_WM_ICON` is not read (smithay does not expose it).

**Kept across restarts.** `host-window.origin` is the `.desktop` entry and `launch` number when the
compositor launched the program or an ancestor, else the executable from `/proc` (X11:
`_NET_WM_PID`). be-sdk-shell reopens a placeholder from that (projects/be3/guides/desktop.md, Program windows).

**Other protocols.** `ext_foreign_toplevel_list_v1` (`toplevel_list.rs`) lists windows to any
client. `wp-content-type-v1` and `wp-tearing-control-v1` are stored but change nothing yet.
`wp_alpha_modifier_v1` multiplies a surface's alpha. `wp-single-pixel-buffer-v1` buffers draw as
one-pixel textures. `ext-session-lock-v1` is not implemented.

## Input

The root's router decides which window a press, motion, scroll or key goes to, and `Compositor::after`
turns what each was handed (`Windows::deliver`) into `wl_pointer` and `wl_keyboard` events. A press
stays with the window it began on, and a key's release comes for the window its press went to, even
once another has the keyboard.
Buttons beyond beui's five are `PointerButton::Other` with their evdev code
(`drive down TARGET button:0x115`).

- **Scrolling** (`State::pointer_axis`): a wheel goes out as `wl_pointer` source `wheel` with
  `axis_value120` and libinput's 15 per notch, so clients scroll their own wheel step. A slide
  between `ScrollStarted` and `ScrollEnded` is source `finger` and ends with `axis_stop`, which
  clients fling from; any other slide is `continuous`, which GTK reads as a trackpoint and Firefox
  scrolls by as wheel clicks (a tenth of its value each).
- **Pen** (`tablet.rs`; beui's `Event::Pen` and `Input::Touchpad` are in projects/be3/guides/beui/platforms.md, Input): a `zwp_tablet_tool_v2` of one tablet made on first use, with pressure and
  tilt. A client that never asked for a tablet seat gets the pen as its pointer.
- **Touch** (`touch.rs`): each finger goes to the surface it went down on, as `wl_touch`; a client
  with no `wl_touch` gets its first finger as the pointer. The seat offers touch only while a
  touchscreen is attached or a finger has been seen, because GTK, SDL and browsers change their
  interfaces when they see the capability.
- **Pointer constraints** (`pointer.rs`): a lock or confinement holds only while its surface has
  the pointer and its window the keyboard. `WindowInfo::pointer` says which.
  `zwp_pointer_gestures_v1` carries touchpad gestures.
- **Held keys**: xkb lets a modifier go only after as many releases as presses, so one lost
  release would hold Ctrl for good. `State::key` drops a press of a key the seat already holds and
  a release of one it does not (beui-platform-drm's `Keyboard` does the same for beui), so pressing
  and releasing a key always lets it go. Keys reach the seat only while a window has the keyboard,
  so `focus_keyboard(None)`, and closing the window with the keyboard, let go of every held key,
  placeless ones too, without telling any window. A window the keyboard moves to straight from
  another enters with the held keys and hears their release, unless the other is no longer shown,
  whose keys are let go of first. `Windows::place(None)` lets go of the pointers held on a window
  too, since the root's router tells a layer that went nothing. A key still physically held when the
  keyboard comes back to a window is not held there until pressed again: deliberately, since
  guessing which key (Left or Right Ctrl) beui's modifiers mean could itself leave one stuck.
- **What a window asks of the desktop** goes to the root as an app's screen asks it, in
  `window-state.asks` (be-lib-ui-types' `WindowRequests`, filled in by be-host-desktop's
  `linux.rs`): a locked pointer, every key while it inhibits shortcuts, and its text field. The
  root grants the lock and the keys as it does an app's (be-sdk-root's `Windows::lock` and
  `intercept.rs`), and Super+Escape takes both back, and lets a confined pointer (which
  the compositor alone keeps) out, until the window is pressed or given the keyboard again
  (`State::take_back`, on `Input::PointerUnlocked`).
- **Keys taken from a window**: a press the root or the session's editor takes (Alt+Tab) reaches
  the window with the keyboard as `Input::InterceptedKey`, and while the window holds keys `State::interrupt_keys` makes its keyboard
  leave and enter again, as an X11 grab would, so their release is no lone tap (Alt alone shows
  Firefox's menu bar).
- **Shortcuts inhibitor** (`shortcuts_inhibit.rs`): while its window has the keyboard,
  `WindowInfo::inhibits_shortcuts` says so.
- **Window drags** (`wl_data_device.start_drag`) go to the window the root's router says the
  held pointer, pen or finger is over (`host-input.over`). Only a shown window takes a drop, and
  the drag icon is not drawn (BE3-296). Files dragged in from the platform (`drive grab FILE`,
  `drive drop`) become the compositor's own drag (`selection/files.rs`) offering `text/uri-list`:
  the root hands on those over a program's window (be-sdk-root's `Embedding::over_program`, then
  `DesktopHost::drag_files`, in order with the window's input) and keeps the rest.

## Keyboard layouts

Settings > Input > Layout takes several layouts ("us,de"), compiled into one xkb keymap with a
group each, for programs (`State::set_keyboard`) and under DRM for the seat (beui-platform-drm's
`Keyboard`). be-host's `input/linux.rs` keeps the active group and publishes
`KeyboardLayoutsWatch` (labels from `named_layouts`, using xkb's `rules/evdev.xml`). The desktop's
`switch-layout` locks a group on the xkb state (`Compositor::set_layout`), which reaches programs as
`wl_keyboard.modifiers`' `group`. In a window be3's own text keeps the outer desktop's layout, so
only programs switch. A group an xkb option switches (`grp:alt_shift_toggle`) is not followed by the
indicator. A keymap that does not compile keeps the last and toasts.

## The on-screen keyboard

beui's on-screen keyboard (projects/be3/guides/beui/space.md, The on-screen keyboard) is the desktop's. In a login
session it opens when a field is tapped with no keyboard plugged in; the Quick settings tile and the
Status bar button open it regardless. The host draws it along the bottom of the focused field's
window and lays that window out above it.

Programs reach it through `zwp_text_input_v3` (`text_input.rs`; there is no input-method protocol,
since the keyboard is the compositor's own). While a focused window's text input is enabled,
`Windows::typing` counts its enables, so re-enabling (GTK, on a tap) asks again. Its keys have no physical place, so `layout.rs` types each with the key that makes it in
the active layout, at whatever Shift/AltGr/level-5 level, with modifiers just around the press: a
German y comes from the US z key. Shortcuts with a letter no key makes (Ctrl+C on Russian), and named
keys, go from their US place. Text no key types (é on US, emoji) is sent as `commit_string`, so a
program without an enabled text input never gets it. X11 programs and programs like foot use no
text input, so the keyboard never opens by itself over them: use the bar's button
(`desktop.keyboard`), which keeps the focus where it was.

## Cursors

In a login session the DRM platform draws the pointer into each output's frame from
`beui_core::drawn_cursor`'s icons, rendered once per icon at the displays' scale (`cursors.rs`;
projects/be3/decisions/our_own_cursors_where_we_draw_them.md). Over a window, a `wp_cursor_shape_v1` shape becomes
its `CursorIcon` (`Windows::cursor`); a `wl_pointer.set_cursor` surface reaches the DRM platform as
a `beui_platform_drm::SoftwareCursor` texture (be-host-desktop's `desktop_host/linux.rs`), and other
platforms as `cursor_image` (`Windows::cursor_image`, shm buffers only; winit shows it, headless
reports it in `drive state`). A null cursor, or a cursor surface with no buffer (how GTK clients
such as Firefox hide the pointer over a video), is `CursorIcon::None`. GTK 3 programs (Firefox,
xfce4-terminal) never use the shape protocol: they draw their own cursor from the theme dconf's
`org.gnome.desktop.interface cursor-theme` names. Under `BEUI_LAYERS=space` the layer draws its own
cursor from the `CursorIcon`.

## Frame pacing

In a login session a frame runs only when an output has flipped (beui-platform-drm's `pacing.rs`),
and `wl_surface.frame` callbacks and `wp_presentation_feedback` are answered by the flip of the
display the window mostly covers (`beui_platform_drm::Flips` to `Compositor::presented`,
`presentation.rs`). Elsewhere they are answered when the window is painted; when nothing presents
(headless, or an occluded window) a shown window that drew is answered on the next frame anyway, so
GTK, which draws only after its last frame was answered, keeps working when driven headless.

`wp_fifo_v1` and `wp_commit_timing_v1` (`pacing.rs`) pace commits against the same presentation. A
fifo barrier clears when the window is presented, or at once while it is not shown, so a FIFO
swapchain never stalls behind a hidden window.

## X11 programs

`Server::start_xwayland` starts `Xwayland` on the first free display with smithay's `X11Wm`
(`xwayland.rs`; projects/be3/decisions/xwayland_starts_with_the_compositor.md). It needs `Xwayland` on `PATH`
(`apt-get install xwayland`) and a writable `/tmp/.X11-unix`; failures are logged as `be-wayland:
Xwayland did not start ...`. Xwayland that stops is started again until it stopped four times
within a minute (a `be_lib_failure_budget::FailureBudget`); then X11 programs cannot run until
be-host restarts, which the compositor says through `on_failure` (`ServerEvent::Failed`), a
notice in be-host. Each X11 window is configured at its place on the desktop
(`State::place`), so X coordinates are the desktop's. X11 `WM_STATE` stays `NormalState`, since
smithay writes `IconicState` only by unmapping the frame. To try it, the log names the display:

    DISPLAY=:0 xterm
    DISPLAY=:0 GDK_BACKEND=x11 xfce4-terminal --disable-server

## Clipboard and the primary selection

be-host's clipboard and the Wayland clipboard are one (`selection.rs`, `compositor/clipboard.rs`).

- A program that sets the selection (through `wl_data_device` or `ext-data-control-v1` /
  `zwlr-data-control-v1`, which `wl-copy` and clipboard managers use) is asked for its text and
  its `image/png`, read without blocking and handed to be-host as one clip (`Context::requests().copy`), so
  both outlive the program; the program keeps its selection with all its types.
- Otherwise the selection is `HostClipboard`, offered under the MIME type of every format the
  host's clip holds (plain text under each text name) and read from the host's clip, by format,
  only when a program pastes.
  A platform cannot say when its clipboard changes, so a program's selection gives way to the
  host's when be-host's window is focused again and the platform's text is no longer the program's.
- X11 shares both through `X11Wm`'s selection callbacks (`State::announce_x11_selection`,
  `State::x11_paste`, `Owner::X11`). Wayland sees an X11 selection's text targets and targets whose
  names hold a `/`. smithay's `X11Wm::new_selection` does not flush its connection, so an overlay
  (`third-party/rust/overlays/smithay/xwm.rs`) does.
- Middle-click paste is off unless the input settings turn it on; while off, the primary selection
  stays empty (`selection/primary.rs`).

To try: `wl-copy TEXT` and `wl-paste` (`wl-clipboard`), `xclip` with `DISPLAY` from `drive env`,
and `drive key ctrl+c`/`ctrl+v` in the host. `drive clipboard TEXT` is a copy in the outer desktop;
between `drive blur` and `drive focus` it also takes the selection from a program.
