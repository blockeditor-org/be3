# The Windows host

`--desktop` on Windows shows the person's Windows monitors and windows inside the desktop shell
(projects/be3/guides/desktop.md). XR is the main target: each shown entry is a panel of its own. A windowed
`--desktop` is a development view with no virtual display, so a focused window comes up on the
real monitor above be-host. `BEUI_PLATFORM=drm` and `--install-login-session` are refused.

Nothing in verify or CI compiles it: after changing it, check it by hand with `./scripts/buck
build '//projects/be3/crates/be-host-win32:be-host-win32[check]' --target-platforms
//projects/monorepo/buck/platforms:windows_x86_64`, and the same for be-host-win32-capture, be-host-win32-input,
beui-host, be-host-desktop and be-host. The logic behind
the Win32 calls is plain Rust tested on Linux with fakes; put new logic there. Running it needs a
real Windows machine (Wine has no Windows.Graphics.Capture).

Not there yet: opening a block's file in a Windows program, packaged (Store) apps, controller
presses into popups, the tray, notifications, media, Wi-Fi, input devices and the lock screen
(Explorer owns them). Deferred input plans: projects/be3/plans/deferred/windows_input.md.

## The crates

- `projects/be3/crates/be-host-win32`: the windows and the session. `Watcher::spawn` runs a thread of its own
  (per-monitor DPI aware, COM, `SetWinEventHook` out of context, no low-level hooks). `Model` folds
  what it reads into a `Snapshot`: entries with stable `EntryId`s, displays first (one per picked
  monitor), then the picked windows Alt+Tab would show with their dialogs (owner, icon, title,
  program id, frame bounds, popups, `Control::Elevated`), the monitors, and whether the secure
  desktop is up (What is watched, below). It also lists
  and launches Start Menu `.lnk` programs, matches their windows by process id
  (`Watcher::launched`), offers power actions, and closes, resizes and maximizes windows. The
  watcher's threading rules are on `Watcher`: break them and the UI thread deadlocks.
- A typed line: the host names `cmd.exe /D /C` as its shell (`ProgramCatalog::shell`), but
  `Win32::exec` runs a command that starts with it as the Run dialog does, never through cmd:
  the line is split into arguments and its first is shell-executed with the rest as parameters,
  so App Paths (`chrome`), documents and URLs open, no console shows, and the launch tracks the
  program's own process.
- `projects/be3/crates/be-host-win32-capture`: Windows.Graphics.Capture of a monitor or window, its newest frame
  a `wgpu::Texture` on wgpu's Vulkan device through a shared D3D11 texture and fence. be-host's
  `RunOptions::device_extensions` adds the capture's `DEVICE_EXTENSIONS` on Windows. One `Device` per
  wgpu device, one `Capture` per entry.
- `projects/be3/crates/be-host-win32-input`: `inject` puts pointer, key and text events into an entry with
  `SendInput`; `reach::target` refuses elevated windows and the secure desktop.

In be-host-desktop, `desktop_host/win32.rs` (`Win32`) is the `DesktopHost`, with the mapping to
`be3:desktop` in `win32_map.rs`, sizes in `win32_shape.rs` and what the pointer does on content in
`win32_content.rs`, all tested on Linux. Only `windows`, `programs` and `power` are published;
`displays` stays unsupported, since the shell's display is be-host's one window.

## What is watched

Nothing outside be-host is listed, read or hooked until the person asks (projects/be3/guides/desktop.md, Which
windows are listed). The seam is `Desktop` (be-host-win32's `lib.rs`), faked by `FakeDesktop`, and
the tests check which of its calls each step makes.

- At start the watcher holds no hook, and `Model::update` reads nothing while nothing is shown or
  awaited (`Model::watching`).
- `Win32::frame` tells the watcher whether a shell watches `PickableWindowsWatch`
  (`Watcher::set_listing`). Only while it does is every window (`EnumWindows`) and monitor
  (`EnumDisplayMonitors`) read, into `Model::pickable`, kept current by a system-wide hook. Closing
  the picker drops the list and that hook.
- A picked window is read by its thread (`EnumThreadWindows`), with its dialogs and popups, and
  hooked by its process. Its process's other threads are read too: those the picker's list saw it
  had windows on, and any its hook reports a window on, so a dialog on another UI thread shows;
  only windows owned by what was picked become entries. A picked display is the only display entry. Once anything is shown, the
  monitors are read, since clipping and a window's off-screen parts need them. A window gone
  (destroyed, or its handle reused by another process) or unpicked stops being watched, and its
  process's hooks go with the last of its windows (`Scope`, `scope::changes`).
- A program launched from the Apps panel is hooked by its process as soon as the launch returns its
  process id, and each of its windows shows as it opens. The launch keeps its process's start time,
  and is dropped once that process exits or its pid names a process started at another time
  (`Desktop::process_started`), so a launcher that hands over and exits is let go. A launch with no process id (a document
  opened in a program already running) shows nothing. Neither does a launcher whose window belongs
  to another process. The person picks those.
- While focus mode holds a window, foreground changes are hooked system-wide, so any window coming
  to the front ends it. While anything is shown, the cursor's moves are hooked system-wide
  (`Hook::Cursor`, `on_cursor_event`), since Windows reports them from its own input processing;
  that callback reads no window. With nothing shown, not even the foreground window is read.
- Nothing picked is remembered across runs. The saved layout's tabs come back as placeholders that
  say the program is not shown and offer Pick its window: its program's windows first, picked with
  the tab's launch id so the window fills it. A window of the same program picked from the bar fills
  it too.

## How entries show

- The watcher starts when the desktop shell is first shown (`DesktopHost::configure` with
  `owned` set), publishes `PicksWindowsWatch`, and registers `Hotkey::DEFAULT` (Ctrl+Alt+Space). The host prints a line to stderr for each rare event and every
  failure, since nothing else shows what a first run on a new machine did.
- `WindowsWatch` is the snapshot's entries; `win32_map::known_window` makes the rest of each
  window's status. A window's name is its Start menu program's (`win32_map::ProgramNames`): the one
  it was launched from, else the shortcut whose AppUserModelID or target matches its program id or
  command, known once the Apps panel has listed programs. The Apps panel's programs carry, as
  `wm-class`, the program id their windows carry: the shortcut's AppUserModelID, else its target
  (`win32_map::host_program`). So a window from last time, kept as a placeholder with its chip
  like any other (projects/be3/guides/desktop.md), starts again from its shortcut on Open or Restore, even one
  the desktop did not launch. Matching by executable misses a launcher whose window belongs to
  another process (its shortcut targets the launcher, its window the program it starts: Electron's
  `Update.exe --processStart`, Steam, `cmd /c`) and a
  path Windows redirects (a 32-bit program's System32 is SysWOW64); without an AppUserModelID
  such a window's chip cannot start it again. A window picked to fill a placeholder's tab, or
  one of the same program, takes its place (projects/be3/guides/desktop.md, Placeholders).
- `place_windows` starts the captures of each entry placed, its popups' with it, and stops the rest.
  `before` takes each capture's newest `Frame`, and `picture` gives the frames as the window's
  surfaces, holding them while the picture is shown. A capture `Lost::Failed` restarts once, then
  toasts (`win32_map::recovery`).
- Popups (owned or same-thread `WS_POPUP` windows) are captured and are popup surfaces of their
  window's picture (`win32_map::popup_rect`), as on Linux. A click on one focuses its toplevel at
  that point (`win32_map::clicked_point`).
- Owned windows are dialogs: the owner is `host-window.parent`, so the shells draw the dock's
  anchored card.
- Captures include be-host's own window (projects/be3/decisions/windows_captures_show_be_host_itself.md).

**Sizes.** `KnownWindow::size` (the child's `intrinsic`) is the size the window last chose itself.
The picture shows the capture top-left at the window's frame size (`win32_map::drawn_size`), and
when the size the window is placed at and its frame disagree by more than 2 px, `place_windows` asks
`be_host_win32::resize_window` for the size it is placed at. `Shaping` remembers the last few sizes asked, so a frame matching one is an answer and
any other is the window's own choice. Displays, minimized, maximized, fullscreen and elevated
windows are never resized. Windows has no least size and no suspended state.

**Fullscreen.** There is no way to make another program's window fullscreen, so the `fullscreen`
action maximizes it (`set_maximized`). `KnownWindow::fullscreen` is set for a window the shell
maximized while it stays maximized, and for any window covering a whole monitor (a game, F11).

## Focus mode

Captures can't take real input, so the mouse and keyboard reach a window by handing it the real
cursor. Only a click on an entry's content starts it: a press and release that moved less than
`win32_map::PRESS_SLOP` (`ContentPress`). `Watcher::focus(id, point)` raises the window and makes
it the foreground; once Windows reports it in front (`Focused::arrived`), the cursor moves to the
release point and is clipped there, so the physical devices drive it natively, elevated windows
included.

- Nothing is clipped before it arrives: winit resets any clip it did not set while be-host's window
  is active, and a window that never arrives must not trap the cursor. `FocusMode::reclip` puts the
  clip back on the events that drop it.
- The cursor is clipped only while the hotkey is registered (`FocusMode::set_hotkey`). Without it
  (still registering, or another program holds it) the window is foregrounded but the mouse stays
  free, and the panel says Alt+Tab comes back.
- Ways back, each ending focus and unclipping (`FocusMode::returns`): the hotkey, or be-host
  becoming the foreground by any means. A window that has not arrived after `ARRIVAL_TICKS` ends it
  as `NeverArrived`.
- On a display entry, the release point on the monitor (`focus::display_point`) is looked up with
  `WindowFromPoint`; if it is one of be-host's own windows (its mirror in the capture) nothing
  happens (`FocusError::OnHost`).
- Nothing else starts it: not a hover, a press that began on a grab handle or space's chrome, a
  drag, or the shell giving the window the keyboard, which it does whenever the dock focuses the
  tab (a chip, a panel's chrome, be-host coming back to the front). `deliver` hands the root's input
  to `win32_content::Content`, popups' too, and only the click it makes (`Act::Click`) reaches
  `Watcher::focus`; its test runs on Linux
  (projects/be3/decisions/windows_shell_focus_does_not_start_focus_mode.md).
- XR controller presses (`PointerId::is_controller`) are injected instead, since a laser has no
  physical cursor.

**What the person is told.** The entry's `KnownWindow::note` (the child's `notice`, shown in the tab
title, never over content; `win32_map::Notes`) says the way back while focused, a refusal until next
focused, or "Click to use this window" on hover. Each change bumps the `changes` signal `listed`
tracks, so `WindowsWatch` is published again (`desktop_host::publish_windows`). A note on a window
partly off every monitor, which the clipped cursor cannot reach and the host does not move, says
how to reach the rest, and a display says to answer the secure desktop while that is up
(`win32_map::told`). Every toast is also a line on stderr.
