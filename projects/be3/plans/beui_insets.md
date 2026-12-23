# beui insets: padding a child may reach into

A container's padding is offered to its children as insets, and a `Frame` with `takes_insets`
reaches out over them (projects/be3/guides/beui/core.md, Insets). Styled `Scroll` takes them
always. What is left is the rows, the window, and what a scroll reveals.

## Rows

A row whose highlight reaches the sides of its panel while its text lines up with the panel's
padding repeats that padding today. With insets it takes the horizontal ones for its highlight
and pads its text by them.

## What a scroll reveals

An item the keyboard or a program scrolls to (`reveal`) stops flush with the edge of the scroll,
which is now the surface's edge, so it lies in the padding. It should stop clear of the insets the
scroll took.

## The window

The runner hands the program only the safe rect (`beui_core::program::safe_rect`,
`beui-runner/src/lib.rs`), and the soft keyboard's inset joins the safe area
(projects/be3/guides/beui/platforms.md). Offered as insets instead, the system bars and the
keyboard let a page's scroll run under them, edge to edge, with its content padded clear of them.

Settled:

- The HTML core's root offers no `env(safe-area-inset-*)`: no page of ours sets
  `viewport-fit=cover`, so the browser keeps the page inside the safe area already, and
  `interactive-widget=resizes-content` takes the keyboard's room out of the viewport.
- `Scroll` has no prop for the sides it takes or for taking none: it takes what the surface
  offers, and what is not at the surface's edge is offered nothing there.

Done means:

- The root offers each window's safe area and keyboard inset as insets instead of shrinking the
  program to the safe rect. A page that doesn't take them looks as it does today. A styled page
  scroll takes them, so its content scrolls under translucent system bars on Android and stays
  clear of them at rest.

## Steps

4. **Rows.** Menu rows, list rows and tree rows take horizontal insets for their highlights,
   replacing any padding they repeat from their panel.
5. **The window's insets.** The root offers each window's safe area and the keyboard's inset as
   insets. Both providers do: beui-runner (`safe_rect` in `beui-runner/src/lib.rs` goes), and the
   window interface the host serves the root guest (`be3:root`,
   projects/be3/guides/apps/runtime.md), whose window reports carry the safe area as the platform
   reports it, in no beui terms, for the root to offer.
6. **Reveals clear of the insets.** A scroll that took insets stops what it reveals short of them,
   on both cores.
