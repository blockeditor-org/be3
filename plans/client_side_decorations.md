# Client-side decorations

Depends on: none. On Windows and macOS, step 3 is simpler after plans/beui_platforms_stand_alone.md
step 3 (several OS windows).

A window's title bar, buttons, shadow and resize edges are drawn by the program, in its own UI,
wherever the system leaves them to the client. The platform never draws them. They need text,
icons and the theme, and under plans/host_as_platform_adapter.md the platform has no fonts, so
the root guest draws them. It already does something like it: the dock draws a floating window's
bar and asks its host to move or resize it (`WindowRequest::BeginMove`, `BeginResize { edge }`),
which be-sdk-beui-platform and Space serve. The winit platform serves neither today and keeps the
OS's decorations. be-host-wayland, as a compositor, answers its own clients' decoration requests
server side.

## The contract

**Reports.** The platform tells the program whether decorations are its job:
- `Server`: the OS draws them, as on X11 window managers and Wayland compositors that offer
  server-side decorations through xdg-decoration (KDE, most wlroots ones);
- `Client`: the program draws them, as on GNOME's Wayland, which offers none, and wherever the
  program asked for a custom frame on Windows or macOS.

It also reports the window's state: maximized, fullscreen, which edges are tiled (to square
corners and drop the shadow), and whether the window is active.

**Mechanisms** the program asks for:
- begin a move, or a resize from an edge;
- show the window menu at a point;
- minimize, maximize, restore.

**Declared regions.** The program declares in its `WindowRequests` where each part of its
decorations is: the caption (where a press moves the window), the minimize, maximize and close
buttons, and the resize margin. The platform answers the OS from the declaration, never by
asking the program at that moment (decisions/beui_hit_areas_are_declared.md):
- Windows hit-tests the frame synchronously (`WM_NCHITTEST`). Snap layouts on Windows 11 need
  the maximize button reported as `HTMAXBUTTON`.
- macOS keeps its traffic-light buttons, inset into a full-size content view where the
  declaration says.
- On Wayland the caption region drives `xdg_toplevel.move`, and the margin `resize`.

**Geometry.** On Wayland the visible window (`xdg_surface.set_window_geometry`) is smaller than
the surface: the shadow and the resize margin lie outside it. Reports and requests tell the
content, the window geometry and the whole surface apart, so a size the program asks for is the
geometry's.

## Done means

- **A beui component draws a window's decorations from these reports.** It is unstyled behaviour
  with a styled face: caption, buttons, a double click to maximize, the window menu on a
  secondary press, and the shadow and rounded corners only while the window floats.
- **be-host shows it on winit** wherever the report says `Client`, on GNOME's Wayland at least.
  It does so with winit's own calls where they exist (dragging and resizing the window, showing
  the window menu, turning decorations off), and Windows' hit test through a message hook (or
  our own window if winit can't host one).
- **A host test paints a window in each state:** floating, maximized, tiled on one edge,
  inactive.
- **Docs:** `guides/beui/platforms.md` has the contract; `guides/beui/docking.md` notes that the
  dock's floating windows use the same component.

## Steps

1. The reports, mechanisms and declared regions in `be-lib-ui-types`. The dock's floating window
   bars declare theirs.
2. The decoration component in unstyled and styled, with a beui-demo page and paintings.
3. winit: Wayland and X11 first, then Windows' hit test and snap layouts, then macOS's inset
   traffic lights.
