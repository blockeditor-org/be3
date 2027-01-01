# The desktop shell

The desktop app (`projects/be3/crates/be-app-desktop`, `src/root/`) is the shell under `--desktop`
(projects/be3/guides/desktop.md). It is a beui app over be-sdk-shell's `Workspace`, with a dock
(`desktop.dock`) whose floating windows hold program and block tabs. It only declares that dock:
be-host's root draws it and manages its windows (projects/be3/guides/desktop/window_manager.md), and
the shell asks a window to show, hide, go to a display or close. Under the windows, display 0's dock
is one `desktop` pane (`hide_empty_bar`, so empty it draws nothing): a tab dropped in its middle
fills it and one dropped at an edge splits it, tiling the desktop beneath the windows. Everything it
shows from the host comes from `be3:desktop` watches, and each control shows only while its watch is
offered.

Test what it declares and does in the app's own tests (`src/tests/`) with be-sdk-test's desk
(`BeuiTest::show_on_displays`, projects/be3/guides/desktop.md, Displays), which shows its dock on the
first display alone, and in the real host with
`./scripts/buck run //projects/be3/crates/be-host:dev -- --desktop` and `drive`.

## The bars

The shell is three dock-level `DockBar`s per display, all declared in `DesktopBody` (`root/bar.rs`),
each a `DockBarSurface` with a `DockBarGrip`:

- Apps (`desktop.bar.apps`, `ProgramsBar`): the Apps button.
- Windows (`desktop.bar.windows`, `WindowsBar`): the window chips.
- Status (`desktop.bar.status`, `StatusBar`): tray, keyboard layout, device tools, status button,
  clock.

By default all three share the bottom band. A grip moves a bar like any dock bar (beside an edge,
floated, or popped out into a window; projects/be3/guides/beui/docking.md, the dock's bars), and the dock saves where
each is and whether it is hidden. Each part lays itself out along its bar's direction
(`bar::bar_direction`): down a side, chips show only icons and the clock stacks.

Things that place relative to the bars:

- A bar button's panel opens away from the bar's edge, as every popup of a bar does:
  each bar provides a `PopupArea` (`bar::keep_popups_clear`). The root keeps what a bar opens inside
  what the display's bars leave of it (its `AnchorSpace.bounds`), so it never covers another bar.
- Toasts gather in the corner of the windows' area nearest the Status bar (`bar::toast_corner`,
  `Shell::clear_of_status`). The level display (`desktop.osd.{n}`) is centred low on each display.

**Displays.** All of them are bars of the shell's one dock. A `bar::ShellBar` is a kind of bar and its
home: a further monitor's, by its `HostDisplay::id` (EDID, else connector, or both where two
monitors have one EDID), or none, the first display's, whichever monitor that is. `bar::shell_bars` declares them for every further monitor there
is, was since the shell started, or the saved layout has bars of (`Workspace::bar_homes`), since the
dock forgets where a bar was that is no longer declared; the ones of a monitor that is away show
nowhere. Their ids are below be-sdk-shell's `SHELL_BARS`, from a hash of the monitor's name. The dock
keeps each monitor's places, starts a new one like the first, and lets a bar be dragged to another
display (projects/be3/guides/beui/docking.md, the dock's bars): the bar's content is then made anew
for the display it is on, whose windows and settings it shows. Each further display's
`HostView::Display` draws only its level display and the Apps panel where no Apps bar shows
(`DisplayBody`).

Hiding a bar (grip menu > Hide, or its `Show` action in the palette) leaves "Show this display's bars"
(`desktop.apps.bars`) in the Apps panel, as a session has no menu
of its own to show it from (`DesktopBody`'s `menu_scope` keeps the dock's toggles out of its windows'),
and Super still opens the panel, centred over the windows' area
(`ProgramsPanelOverlay`).

## The Status bar

- Tray items (`root/tray.rs`, projects/be3/guides/desktop/linux_services.md).
- Keyboard layout indicator (`desktop.layout`, `root/layouts.rs`) while there is more than one
  layout.
- Device tools, each behind a display setting: on-screen keyboard (`desktop.keyboard`,
  `keyboard_in_bar`; it does not take the focus from the field), rotate (`desktop.rotate`,
  `rotate_in_bar`, when the host reports a screen) and refresh on e-paper.
- The status button (`desktop.status`, `root/status.rs`): the Wi-Fi, volume and power icons that
  apply. It opens Quick settings (`desktop.quick`): tiles for Wi-Fi (`root/wifi.rs`), the
  on-screen keyboard, rotate and refresh; the volume slider up to `MediaLevel::LOUDEST` (150%) with
  mute and output (`root/volume.rs`); and the power row (`root/power.rs`), which confirms restart,
  power off and log out and shows `PowerAvailability`'s reason on each action it does not allow.
- The clock (`desktop.clock`, `root/clock.rs`) with the unread notification count; it opens a
  calendar month with the day's events beside the notification history (`root/calendar.rs`,
  `root/notifications/history.rs`). The events come from a database calendar view the desktop
  creates once and remembers in its `KeptCalendar` view state. Toasts make way while it is open.

While the session is ending, a toast at the top (`root/ending.rs`) names the programs still open, with
Cancel and End now (projects/be3/guides/desktop/login_session.md, Power and logging out).

## The Apps panel

The Apps button (`desktop.apps`, `root/programs_panel.rs`) and a tap of Super alone
(`desktop.apps.toggle`, registered while the host offers `ProgramsWatch`) open the panel
(`desktop.apps.panel`). Super opens it on the display the pointer was last over
(`beui::native::last_pointer`), else the focused window's, else the first, at that display's own
Apps bar, else at one dragged there from another; with no Apps button on that display it is
centred over the windows' area. It holds:

- the program search (`root/launcher.rs`, a `styled::SearchList`), while `ProgramsWatch` is
  offered: a grid of tiles for an empty query (`desktop.apps.item.ID`), a list narrowed by name,
  keywords and comment otherwise, ending with a row that runs the query as a command through
  the shell the host names (`ProgramCatalog::shell`; `desktop.apps.item.run`), offered only once
  the host has named one. It keeps a fixed height so the field stays put.
  `ProgramCatalog::listed` is false until the host has scanned once ("Loading programs…").
- the sessions (`root/sessions.rs`): every non-desktop session in the account's settings, opened in
  a floating window, and New session.
- "Show this display's bars" while one is hidden.
- Menu (`desktop.apps.menu`), be-host's menu.

## Window chips

`WindowChips` (`desktop.windows`, `root/windows.rs`) is built from the dock's tabs and their
children's statuses: displays, then windows, then placeholders, then the block windows the shell
opened, in tab order. The focused chip is drawn pressed and a hidden one hollow; a click shows and
focuses a window (`Workspace::show`), and a click on the focused one hides it (`Workspace::hide`).
Each chip's context menu offers Hide or Show, Close, End program (`<chip>.end-program`) while its
program is not responding and, with several displays, "Move to display N"
(`<chip>.display.<n>`). Where the host picks (`PicksWindowsWatch`, Windows), it also offers Stop
showing (`<chip>.unpick`), the empty row says "Nothing shown", and an Add button
(`desktop.pick`, `root/picker.rs`) after the chips opens the picker: displays, then windows, as
the host lists them while it is open (`PickableWindowsWatch`). A row picks its entry and closes it. A placeholder's chip offers Open and Dismiss, and a Restore chip
(`desktop.windows.restore`) opens every placeholder. `display_of` lists a window on the display
holding most of it.

Along a horizontal bar the chips share the band's length like a taskbar's: they split it evenly up
to `CHIP_WIDTH`, switch all to icons below `CHIP_LEAST`, then scroll inside their own `Scroll` (so
the grip stays put), revealing the focused chip. An empty row shows "No windows"
(`desktop.windows.none`) a chip wide.
