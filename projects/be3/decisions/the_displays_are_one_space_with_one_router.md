# The displays' windows are one space with one router

A root shows a window on each display: its host's own on the first, and one it opens on each
other (projects/be3/crates/be-root/src/guest/displays.rs). be-sdk-root routes, focuses and
lays out all of them as one window, the desktop: its points start at the host's window's top
left, and each window shows the part its display covers (`Embedding::show_in`,
be-sdk-root's `desktop`). What comes in for a window is moved onto the desktop before it is
routed, and what the root draws is split into the windows it is over as it is handed to the host.

## Why

- A window dragged from one display to the next, a menu hanging past an edge and a drag between
  apps cross displays with nothing to hand from one window's state to another's: there is one
  pointer, one focus and one carry, as there is one person.
- Chords are intercepted once: whichever window has the keyboard, the one router hears them.
- A layer keeps its id and its press as it moves between displays, or shows on two at once.
- `be3:root` stays a list of windows with layers, so a root in another GUI framework may
  treat its windows as separate. The one space is this library's.

Offscreen windows keep a router each, since their points are no part of the desktop: input on a
layer showing one (`Surface::Offscreen`) is routed on in that window.

A popup or a window an app opens needs no OS window to leave the window it came from: on the
displays it is a layer of the desktop, shown on every display it is over.

## Rejected

- A router per display, as each window's input arrives: the focus, a held press, a carry and a
  move of a window would each need handing over at every edge, and a window across two displays
  would need two layers with two ids.
- A window of the host's stacked over its own on the first display: it would show the same thing
  twice, and which of them had the keyboard would depend on the platform.
