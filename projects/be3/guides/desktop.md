# The desktop

be-host is also a desktop: under `--desktop` its shell is the desktop app (`projects/be3/crates/be-app-desktop`,
app id `be3.desktop`) instead of workspace-ui, and the host shows other programs' windows inside
it. This guide is what every host shares. The rest:

- projects/be3/guides/desktop/shell.md: the desktop app itself: its bars, Quick settings, the Apps panel, the
  window chips.
- projects/be3/guides/desktop/window_manager.md: the window manager the root runs over the
  session's windows, tabs and bars: window keys, displays, bands that hide.
- projects/be3/guides/desktop/linux.md: the Linux host, a Wayland compositor that also runs on the displays as a
  login session (`BEUI_PLATFORM=drm`), and its parts under projects/be3/guides/desktop/.
- projects/be3/guides/desktop/windows.md: the Windows host, which shows Windows' own monitors and windows.

`--desktop` is parsed in be-host's `src/arguments.rs` for every native platform. On macOS it is the
shell alone, with no program windows, tray, media, power or lock screen. The web and Android have
no `--desktop`.

Only `--desktop` hosts program windows: `Platform::desktop` (`src/host_platform.rs`), set by `run_as_desktop`, makes be-host
start the platform's `DesktopHost` (Linux's compositor and Xwayland, Windows' window watcher), and
only then are the package's `windows` and `programs` offered. Any other run answers those two
`unsupported`, so it lists no program windows and no programs to launch. A desktop refuses to start on a data directory another be-host already runs on
(projects/be3/guides/running/native.md).

Under the root, which be-host runs natively (projects/be3/guides/apps/runtime.md, The root guest), `--desktop`
makes the desktop app the
session's editor the root shows, with the desktop's OS services
(`run_as_desktop`: the screen lock and its power actions, notifications, the tray, screenshots); the
root shows the lock on its own lock screen (`host.lock`) and locks on Super+L through
`host.lock-session`. Its compositor
runs in be-host (`RootShell` drives `DesktopHost`), and a program window the desktop
places is a `Surface::Host` layer of the root's, which `RootShell` configures to its place's size
and draws from the compositor's picture of it (`DesktopHost::place_windows`, `picture`). The
compositor is told the layer's whole transform, so a window the root shows zoomed or turned keeps
its popups on the screen as it shows there and counts as on the output it covers most. A
window's popups the host tells the root each frame (`frame-request.host-popups`), and the root
shows each in a layer of its own over every window, as a view anchored outside its window
escapes it, which takes presses there; over a window, the cursor its program asks for shows
(`frame-done.cursor-window`). What the
root's router delivers to a window's layer comes back with the root's frame (`frame-done.host-input`)
and is handed to the compositor (`DesktopHost::deliver`). The root
floats the app windows the desktop opens (be-sdk-root's `floating.rs`).

To run it headless: `./scripts/buck run //projects/be3/crates/be-host:dev -- --desktop`, then drive it
(projects/be3/guides/running/drive.md). The host test `holds_the_desktops_bars_and_opens_their_grips_menus`
(projects/be3/crates/be-host-tests) does the same. The desktop app's own tests run the shell on be-sdk-test's
desk (Displays, below).

## The `be3:desktop` package

Everything the desktop gets from the host comes through `be3:desktop`, a package beside the core
app protocol (`be_sdk_api::desktop`, its `#[interface]` modules). It has one interface per part of the session
(`windows`, `input`, `displays`, `power`, `media`, `wifi`, `epaper`, `notifications`,
`screen-lock`, `programs`, `tray`), each a latest-value watch (`WindowsWatch`, `PowerWatch`, ...)
plus functions where the desktop asks something of the host (`power::request`, `epaper::refresh`).
A compositor in another language could implement it from its description alone.

- An app uses it only by naming `be3:desktop` in its manifest's `extensions`: the desktop app,
  workspace-ui (for program windows) and settings (displays, input devices, remaps). The host
  denies every other app.
- What is published: be-host-grants' `published` (`offered`). On Linux, the whole package (its
  `windows` and `programs` only under `--desktop`); on Windows, under `--desktop` only, `windows`,
  `programs` and `power`. Elsewhere every watch answers `unsupported` and calls are dropped.
- Each watch is published as soon as the service behind it runs, even empty.
- Only the shell watches windows and contacts, and only it calls `windows` (`shell_only` in
  `published.rs`). Screen input, which walls the pointer and takes touches, is the root's alone, on
  its own interface with the host.
- The desktop app shows a control only while the host offers what backs it
  (what `be_sdk::desktop::Desktop` answers of it is some), so an unsupported interface simply hides its controls. Settings does
  the same at a finer grain: `InputReachWatch` says where keymap, key repeat and middle-click paste
  take effect, `InputDevicesWatch` gates pointer settings and remaps, `DesktopBarWatch` the bar's
  buttons.

## The host side

be-host reaches the platform through `be_host_desktop::desktop_host::Host`, the platform's
`DesktopHost` (projects/be3/crates/be-host-desktop): a trait of associated functions (start, list and act on
windows, launch) whose defaults do nothing, so a platform with no desktop writes none. Its `Source`
is the `ProgramSource` that lists installed programs and runs one; `programs/installed.rs` is the
one `Programs<S>` over it, which scans on a thread, holds launches until the list is in and
publishes `ProgramsWatch`.

Work off the UI thread hands its results back through `be_host_base::host::mailbox`: a worker
`Post::send`s a value, which wakes the event loop, and the handler runs on the UI thread at the
start of a frame, so nothing polls. Letters from one thread arrive in the order it sent them;
how they travel is the platform's (on the web, by `postMessage`: projects/be3/guides/running/web.md). A
thread that may not share the mailbox's memory (the web's workers) sends through
`Post::across()`, made on the mailbox's thread: an `Across<T>` sends each letter as its bytes
(be-wasm-schema's), which the mailbox decodes as it delivers it; on the web a worker's letter sent as a
value is dropped with an error. On the web only the page makes mailboxes, so an `Across` there
is its mailbox's number and travels to a worker in the bytes it starts from. Dropping the `Mailbox` drops whatever is still on its way. A
handler that needs `&mut` state its owner holds is made on a `host::Desk<C>` and runs when the owner
calls `desk.deliver(&mut c)` (the platform's hand-overs and logind, `Programs`, `ScreenLock`).

The host keeps what it knows of each window in be-host-desktop's `KnownWindow` and publishes only
its `listed()` part, from an effect (`desktop_host::publish_windows`) over the platform's windows
(`DesktopHost::listed`, which tracks what it reads), so nothing compares a counter each frame.
`be_host_desktop::naming::window_name` names a window everywhere it shows: the program's name, then
" — " and the window's title when it says more. The name comes first from
the program the desktop launched the window from (`origin.program`), else the desktop entry (Linux)
or Start menu program (Windows) matching the window's program id.

## Program windows

`WindowsWatch` lists every entry the host could show: program windows (`kind: window`) and, on
Windows, whole displays (`kind: display`). Each entry (`host-window`) holds only what the shell
needs to place it: id, kind, parent, modal, program id, origin, the size the program picked and
whether it asked to be maximized. Only the shell instance gets
this watch; a session opened inside the desktop is a block window and sees no program windows.
Everything else about a window is its child's `child-status`, and the shell acts on it as on any
child.

**A program window is a tab.** be-sdk-shell's `Workspace` has one tab model whose content is a
block or a program (`program.rs`: `Program { window, record }`). Program tabs take keys from the
same counter as block tabs and are saved with the dock layout in the `SavedLayout` view state
(`saved::SavedProgram`). The desktop app floats each in a dock window of its own (`ProgramWindow`);
workspace-ui puts them in its editors pane, or floating where the host opens windows (in space).
`program::place` binds windows to tabs.

**Child status to the tab** (`program::WindowBody`, `Workspace::hear`): `title` and `icon` onto the
tab, chip and dialog header; `group` onto `DockTab::group`; a count up of `raised` shows the tab and
gives it the keyboard; `fullscreen` toggles the tab's full screen, whose state goes back as
`child-placement.fullscreen`; `rung` flashes the chip; `unresponsive` shows "Not responding" in place
of the tab's title, and else `notice` its words (the Windows host uses it to say how to get back;
Linux sets none); `intrinsic` is the size the
program picked, which only a dialog's card follows (a new card opens at the listing's `size` until
the status is first heard, so it never shows or configures its program at a placeholder size first).
A new window's dock window is declared at the listing's `size` (or a default size when there is
none), filling its area when the listing says `maximized`, so the program is never told another size
first, unless its display has no room for that one; the window manager says where it opens
(`DockWindowOpening`, projects/be3/guides/beui/docking.md); a window filling a placeholder takes the
placeholder's place and size. `close-child` asks the program to close; the tab stays until the
window leaves the list.

**What the root does itself.** What a program asks of the window that shows it goes to the root's
dock without the shell (`WindowAsk`, be-root's `serve_windows`): to be moved or resized by the press
it holds, its window menu, which is its tab's opened where it asked, and to be minimized, which
hides the dock window until its chip or a raise shows it, where the shell lists hidden windows
(`DockTab`'s `may_hide`), and nowhere else.

**Which windows are listed.** On Linux be-host is the compositor, so every program window is its
own and is listed as it opens. On Windows be-host is one program among others: it lists, reads and
hooks nothing outside itself until the person picks a window or display in the shell's own picker
(drawn by the shell, so it shows in VR too), or launches a program from the Apps panel. The shell
learns the difference from the `picks-windows` watch, which only such a host answers (true): it then
shows the Windows bar's Add button (projects/be3/guides/desktop/shell.md) and offers Stop showing on a chip.
The `pickable-windows` watch is the picker's list; the host looks for windows and displays only while
a shell watches it. `pick` shows one of its entries (answering a launch id, as a launched window
does) and `unpick` stops showing an entry, which then leaves the `windows` watch.

**Shown and hidden.** The host keeps no shown state: whether an entry shows is the dock's. A new
window's tab opens shown. A hidden dock window (`DockHostLayout::hide_window`) places no body for
its tabs, so `UnshownWindows` (placed by both shells beside `WorkspaceDialogs`) keeps every listed
window the dock does not place (`DockingLayout::is_shown`) placed with `ChildMode::Hidden`. It
takes no room and draws nothing, the host suspends it (Linux) or stops capturing it (Windows), but
its status keeps arriving, so a hidden window's raise can show it again. The first status heard is
taken as it stands, so a restarted shell does not replay old raises or bells.

**Dialogs** (a toplevel with a parent: an xdg parent or xdg-dialog, an X11 transient, a Windows
owned window) are not tabs: be-sdk-shell's `WindowDialog` declares each as a `DockDialog` of its
parent's tab, drawn as the dock's anchored card. A parent missing from the list does not count
(`listed_windows`), and a parent can appear after the window shows (GTK 3 sets it after the first
commit), so a window moves between tab and card. A modal dialog dims its parent and takes the
keyboard when the parent is pressed.

**Popups** of a toplevel are a `Window` of role `WindowRole::Popup` placed `Over` the window the
toplevel is in, opened again whenever their corner moves.

**Placeholders.** A program tab with no window draws "X is not running" with Open and Dismiss;
where the host picks, "X is not shown" with Pick its window first (be-sdk-shell's
`window_picker::PickableList`, which the desktop's Add button shows too).
Open launches with the tab's key as the launch id (`ProgramAction::Launch { launch: Some(key) }`),
so the window fills that tab. A window whose program cannot be started again leaves no
placeholder. When `PowerAvailability` says the session is ending, closing windows leave
placeholders (`Workspace::keep_through_ending`), so nothing open when a restart begins is lost.
Window ids never repeat across runs, so a saved record is only adopted by its own window. Programs'
arguments are not saved (projects/be3/decisions/kept_windows_store_no_program_arguments.md).

**Drawing.** `RootShell` draws a placed window child from the desktop host's picture of it
(`DesktopHost::picture`), in its layer's place. Window pictures paint, so paintings and `drive
paint` show what programs drew. Closing a window only ever asks its
program. The root asks the host to close a program window its session's editor placed
(`close-child`, be-sdk-root's `children`, `host.close-window`).

**A program that stopped answering** is told by its window's `child-status.unresponsive` (missed
pings under Linux, `IsHungAppWindow` on Windows). Its tab says "Not responding" in place of its
title, and the menus of its tab and chip then offer End program, which asks once
(`OpenDialog::EndProgram`), as whatever it had not saved is lost, and calls `windows.end-program`.
The host ends the window's own process (`DesktopHost::end_program`), and nothing if the program
answered meanwhile. Linux kills it only if the compositor launched it and no other window of the
process answers, and else disconnects it, which the question says of one the compositor did not
launch (`WindowOrigin::foreign`). Windows asks whether the Store app's window inside a frame answers,
not the frame, and refuses, saying so, for Explorer, for a Store app whose own process it cannot
find and for a program with another window that answers (be-host-win32's `ending`).

## Displays

The desktop is one space in points: the displays as arranged in Settings > Display, or side by
side along their bottom edges. `DisplaysWatch` gives each `HostDisplay` its `rect` and `scale`.

- Each display gets a window of the root's (be-root's `guest/displays.rs`: the host's own on the
  first, one it opens on each other) with its own view of the shell: display 0 the main view,
  each further one a `HostView::Display(n)` of the same instance, which a beui app gives what it
  draws there with `Editor::show_on_displays`. The desktop app's main view declares the one dock,
  with the windows and every display's bars, and draws pickers and toasts; each further display's
  draws its level display (`root.rs`, `DisplayBody`).
- The dock's windows are drawn by the root, in one document over every display
  (projects/be3/guides/desktop/window_manager.md). The rest is about the windows an app opens itself
  (`windows` in the screen request), each a host window view (`HostView::Window`) placed in desktop
  points, which the root floats (be-sdk-root's `floating`).
- The window manager without signals is the `be-sdk-window-stack` crate: window requests (`ask`),
  stacking (`raise`, `settle`), moves and resizes, work areas (`keep_in_work_areas`, `fitted`,
  `home`) and placement. be-host wraps it in signals, and be-sdk-test's desk runs it directly, so
  app tests drive the same window manager.
- Every screen request carries the view's `origin` in desktop points; an app keeps each window's
  rect from it (`WindowReport::Moved`), and asks to move a window with the `place` request.
  `BeginMove`/`BeginResize` hand the press to the host.
- A display's work area is what its bars leave of it, which the root's dock says
  (`DockHostLayout::area`). A window keeps only its grip, the top-left corner
  where its handle is (`be_sdk_window_stack::KEPT`), on some display's work area (`reachable`), so
  it can always be grabbed again; the rest of it may hang off any edge or over any band.
  be-lib-geometry's `Rect::grabbable` is that one rule, which be-sdk-window-stack and beui-dock-host's floating windows
  call, each with its own grip. A window taller or wider than a work area a band insets shrinks
  to it (`fitted`), except a `WindowLevel::Fullscreen` window (a fullscreen tab's, of a dock
  the root does not host), which covers the whole display; a window on no display (unplugged) moves to the nearest. A window moved past
  where its grip can be reached follows the pointer on a rubber band, and let go, springs back from
  there at the speed it was moving (be-sdk-root's `floating::Sprung`, on be-lib-motion's `Band`);
  a move or resize follows only the pointer that pressed the window. Keeping only changes where a window shows
  (`Stacked::show_at`), never where it is wanted (`Stacked::wanted`, set by the user's and the app's
  moves): a window pushed in by a smaller or unplugged display goes back once there is room. Its
  `host-place` is the wanted place, which its opener may save and reopen it at.
- A window is drawn on the display holding most of it, at that display's raster scale; while it is
  moved, on every display it overlaps.
- A view draws its surface, every child it places and its marks over them (`frame-report.marks`: a
  splitter's line and reach) under the windows opened from it, and only its overlays (menus,
  scrims) above them, for drawing and input.
- The root routes the displays' input as one space
  (projects/be3/decisions/the_displays_are_one_space_with_one_router.md), so the pointer crosses
  displays with a press held, and what is dragged lands on any display.

A windowed `--desktop` is one display, be-host's window, and so is a headless one unless
`BEUI_HEADLESS_DISPLAYS` gives it several (`Options::displays` in a host test).

App tests use be-sdk-test's `BeuiTest::show_on_displays`, which hosts the views and windows as
be-host does: input in desktop points (`desk_press`, `desk_drag`, `desk_moves`, and `click`,
`hover`, `drag` by test id), and `desk_snapshot` paints a display with its windows and layers.
Without it an app draws its windows inside its frame.

## A shell that stops

When the shell app stops (panic, trap, hang, session failure, or Kill in Running Apps), be-host's
`watch_shell` closes it and its editors, and shows the host's session and profile picker
(`Screen::Sessions`) with a Copy report toast. Choosing a session opens a fresh shell; the program windows
stay. On Linux `Compositor::set_owned(false)`, set through `desktop_host::configure` whenever no
shell is on screen, takes input from the clients and pings them every `PING_TIMEOUT`, so a client
that froze meanwhile is shown as not
responding. The new shell restores each window into the tab that last held its `HostWindowId`. To
try it: Apps panel > Menu > Running Apps, then Crash or Kill beside `be3.desktop`.

## A layout that cannot be read

When the `SavedLayout` view state does not decode, the desktop starts nothing from it and saves nothing
over it: be-sdk-shell's notice (`workspace.layout`; projects/be3/guides/blocks/workspaces.md, View state)
offers Reset layout, Exit and Copy report. Running programs show behind it as windows but are not
saved until a reset. Exit is Log out in a login session.
