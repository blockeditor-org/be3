# The Windows desktop watches only what the person picks

Depends on: none.

The user's decision: `--desktop` differs by platform. On Linux be-host is the Wayland
compositor, the whole desktop, so every program's window shows as soon as it opens. On Windows
be-host is one program among others and owns none of their windows, so it watches nothing
outside itself until the person asks for it in the UI, and then only the windows and displays
they picked. Until then it does not even know which windows or monitors exist.

Today `Watcher::spawn` (crates/be-host-win32/src/win32/watcher.rs, desktop.rs) runs from
startup: it enumerates every window (`EnumWindows`) and monitor (`EnumDisplayMonitors`), hooks
window events system-wide (`SetWinEventHook`), and publishes them all as `WindowsWatch`
(guides/desktop/windows.md).

## Steps

1. **Nothing at startup.** Under `--desktop` on Windows, no enumeration, no event hook and no
   capture runs until the person asks. The desktop shell shows an empty state with a way to add
   a window or display.
2. **Picking.** Adding a window or a display asks the person to choose one. Prefer Windows' own
   picker (`Windows.Graphics.Capture.GraphicsCapturePicker`), which hands back only the chosen
   item, so be-host never lists the others; enumerate only if the system picker cannot serve
   (for example a display, or a window it cannot return), and then only while the person's own
   picker is open, dropping the list when it closes.
3. **Watching only what was picked.** Track each picked window (its title, bounds, closing,
   focus, popups and owned dialogs) by its own handle and process, with event hooks scoped to
   that process or window (`SetWinEventHook` with its process and thread ids) instead of
   system-wide. A picked display is watched alone. Unpicking, or the window closing, stops its
   capture and its hooks. What was picked is remembered with the session's view state, and on
   the next start it is offered again, not reattached silently.
4. **Programs launched from be-host.** A program the Apps panel launches is something the person
   asked for: its windows may be matched by process id and shown, scoped to that process.
5. **Keep Linux as it is.** The Wayland compositor's behaviour does not change; the shared
   desktop shell takes the difference from the platform's `DesktopHost` (an "every window is
   ours" flag or a pick request), not from `cfg` in shell code.
6. **Guides.** guides/desktop/windows.md and guides/desktop.md describe the platform difference.

Done when: on a Windows build, starting `--desktop` makes no window or monitor enumeration or
system-wide hook (checked in be-host-win32's tests through its Win32 seam, which the existing
Linux-run win32 tests already fake), a picked window is the only one watched and captured, and
unpicking stops it. Testable on Linux through the same seams; a run on a real Windows machine is
left for the user.
