# The window manager

be-host's root runs the outermost dock of a session's frame: it draws the windows, tab strips and
bars the session's editor declares, whether that is the desktop or workspace-ui, and does the same
with them under both. The code is `projects/be3/crates/be-root-desk` (`Desk`), a beui component over
beui-dock-host's `DockHost` (projects/be3/guides/beui/docking.md), tested on its own (`src/tests/`,
which hold the paintings of what docks draw on the desk). be-root's `guest/dock.rs` puts it over the
session's views: one document spanning every display, whose dock's bodies are the session's own
views showing through it. It is laid out once, at the lowest of the displays' scales, and drawn on
a surface for each (be-sdk-beui-root's `Canvas`), its text drawn anew at that display's scale and
only where something changed there. Each display's window has an accessibility tree of its own, told
only what changed of it: a window, a bar or a menu is described whole on the display it shows most
on (`Accessibility::set_parts`). The root's layers and input go by the whole
(`Embedding::show_pieces` says which window shows which piece). An app in a window that only moves is
not stepped for it (projects/be3/guides/apps/children.md, Under a root), unless it opened that
window itself: it is told each place, to open the window there again.

The shell declares its dock as any docked app does (projects/be3/guides/beui/docking.md, the host
seam), windows and every display's bars, from its main view. It hears each window's place, each
bar's display, the tab focused and the area the bars leave of each display, and asks for a window's
place with one request (`DockWindowPlace`). It binds no window key
and knows of no hidden band.

`Desk` hands the dock the displays, each with its number, its monitor's name and its rect
(`DockHostLayout::set_displays`). The dock lays each one's bars out along its edges, and what they
leave is its work area, so a window snaps to, is maximized over and is kept within the work
area of the display it is mostly on, or nearest, and a snapped one fills its share again whenever
that area changes or its display goes. Bars and views go by a display's number, never its place
among those shown. A window dragged over a bar passes beneath it. A
fullscreen window covers its display's bars alone.

## Bands that hide

In `edges.rs`. Where the host says what happens at the screen's edges, a docked band's grip menu
offers Auto-hide; an auto-hidden band, and every band over a fullscreen window, hides
(projects/be3/guides/beui/docking.md, hidden bands). `HiddenBands` asks the host, in desktop points,
for a wall along each hidden band's edge, a strip just inside it that captures fingers, and, while
the band is out, a region a thickness around it (`WatchedScreen`), and hears back what happened at
each (`ScreenInputState`; projects/be3/guides/beui/platforms.md, screen input). The host holds no
policy: every rule is in `edges.rs`. A push counts only once the pointer has rested against the wall
for `SETTLE`, and the first band's thickness of it brings nothing out, so a pointer overshooting on
its way to something by the edge never shows a band. Beyond that, pushed distance brings the band
out as far, draining once the pushing stops; past half its thickness it opens all the way and the
wall lifts. A swipe follows the finger and opens past half when let go. A band opened by the pointer
starts sliding away the moment nothing keeps it out: the pointer has left its region and no bar
holds it, or the host first reports that region with the pointer already out of it. While it slides
away the region stays, and the pointer coming back brings it out again. One opened by a finger goes
when a finger lands outside its region. Any menu or panel open from a bar holds its band out
(projects/be3/guides/beui/docking.md, hidden bands), so Super opens Apps from an auto-hidden Apps
bar and a grip's menu stays usable. A host that says nothing of the edges (a windowed desktop) has
bands stay, but those under a fullscreen window.

## Window keys

`window_keys.rs` binds the dock's `window_actions` at `KeyAt::Window`, capturing, so they work over
programs; with no floating window they do nothing, and none works while the screen is locked. Next
tab and Previous tab are on Ctrl+Tab, except in a session that shows the windows of programs, which
keep it.

| Action | Linux | Where the system keeps Super |
| --- | --- | --- |
| Close window | Alt+F4 | Ctrl+F4 |
| Snap left or right half | Super+Left/Right | Ctrl+Alt+Left/Right |
| Maximize | Super+Up | Ctrl+Alt+Up |
| Restore a snapped window, else hide it where the shell lists hidden windows | Super+Down | Ctrl+Alt+Down |
| Show desktop | Super+D | Ctrl+Alt+D |
| Move to next or previous display | Super+Shift+Right/Left | Ctrl+Alt+Shift+Right/Left |
| The program's next window | Super+` | Ctrl+Alt+` |
| Full screen | Super+F | Ctrl+Alt+F |
| Next or previous tab, newest first | Super+Tab, Super+Shift+Tab | Ctrl+Alt+PageDown/PageUp |
| Next or previous document in a tab of several | Super+PageDown/PageUp | Ctrl+Alt+Shift+PageDown/PageUp |
| Window switcher | Alt+Tab, Alt+Shift+Tab | the same |
| Leave the switcher | Alt+Escape | the same |

The host tells the root whether the system keeps Super (Windows, whose shell takes Win+arrows and
Super+Tab, and where Alt+F4 closes be-host itself). A key with nothing to do (Super+Up on a
maximized window) is not taken, so it reaches the program. A Super chord is not a Super tap. To
drive the switcher, hold Alt across the presses: `drive keydown alt; drive key tab tab; drive keyup
alt`. Super+drag moves a floating window and Super+right-drag resizes it.
