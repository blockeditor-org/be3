# E-paper frames: what flashes, lags or breaks on the PineNote under `--desktop`

Depends on: none at the plan level; see each step.

The PineNote's panel draws a frame fast (dithered black and white) while anything animates or
input is held, and in the slow four-grey waveform otherwise (projects/be3/guides/pinenote.md, E-paper). A
four-grey update flashes, so the same place drawn that way twice in a row, or a state drawn and
replaced a frame later, shows as flicker. This plan finds every such frame, every lag and every
bug a person meets on the PineNote's session, and fixes them, on the root be-host runs once its
own UI is gone (projects/be3/plans/host_as_platform_adapter.md: be-host's `src/ui` and `src/compositor` are
deleted and be-root is the only root).

## Targets

- **One heavy update per change.** A gesture that ends in a new state reaches the panel as at
  most one four-grey update of each area it changes: `drive epaper` reports no `twice` and no
  `short-lived` problem. Fast frames and their one settle are fine.
- **No state that should not exist.** No placeholder, half-built header or old value is drawn
  between the state before and the state after (an editor opening shows the last state, or
  nothing, until its first frame, never a chain of placeholders).
- **Ink at the pen.** Ink covers each pen sample in the frame that delivers it: `frames until
  inked` all `after 0`, in a release build with the apps' code warm.
- **Nothing drawn for a hovering pen.**
- **Testable headless.** Everything here can be shown and checked in `:dev` and in tests.

## The method

Run be-host headless as the PineNote's session runs it, in release
(projects/be3/guides/pinenote.md, Trying it without one). Drive each gesture with
`tap`, `touch` and `pen`, not `click`, which moves a mouse there first and draws hover states a
finger never makes. Around each gesture, `drive record start DIR` / `record stop`, then
`drive epaper DIR [--strips]` (projects/be3/guides/running/drive.md). Record each gesture twice and read the
second, so the apps' code is warm.

Gestures to cover at least: opening a new and an existing block of each kind (text, canvas,
chat, a file opened in a program), switching the side pane's tabs, renaming in the files pane,
the editors' menus and the block picker, the desktop's Apps panel and Status bar, bringing a
window to the front, the on-screen keyboard, typing and pasting into a long text,
scrolling (finger, wheel), pinch and pan, a pen stroke and the eraser on a canvas, a hovering pen,
importing a file, and
a restart keeping view state.

## Steps

The steps are what the method above found over every gesture listed, on a release build
headless at the PineNote's size (936 × 1248 points at 1.5), each gesture's second recording. What
met its targets: ink and eraser (every sample inked in the frame that delivers it), pinching and
panning a canvas, scrolling by finger, typing, pasting, the editors' menus, Quick settings,
closing the keyboard, and a text's scroll position across a restart.

7. **An opening editor's bars come with it.** Its body stays empty until its first frame, and one
   in a hidden tab is kept, so a switch of tabs draws once. But a text or canvas in a session
   still changes the picture seven or eight times as it opens, over about two seconds: its tab
   with an empty body, its header's More button, a loading bar once 300 ms have passed, Undo and
   Redo, those twice for a frame, its first frame, its tool bar, then the body at the height the
   bar leaves. Each is an answer the next needs. The app says its menu at once, and its dock only
   once the dock's saved layout was read (`docked/saved.rs`), so the session shows the menu before
   the dock joins it and shows it on its tab, and a frame longer. The bar's size is known once the
   app laid it out, the session's dock lays the body out for it, and the app draws the body again.
   No app can avoid it alone: what draws on the panel has to know that something is opening
   (`Children::opening`) and hold what is not yet whole, for a bounded time. Done when: opening an
   existing text in a session changes the picture twice at most, the tab and then the editor
   whole. Crates: be-sdk-root, be-root, beui-platform-drm.
10. **A raised window's grip draws once.** Raising a window from its chip draws each area once but
    its tab bar's grip, which is drawn as focused and a frame later as not, once the dock inside
    the window has the keyboard. Done when: `drive epaper` reports no problem for it. Crates:
    beui-dock-host, be-app-desktop.

Only a device can tell how these look and how long they last: the panel's waveform times and
ghosting, whether its own slower refresh merges two updates recorded here apart, frame times on
its CPU and GPU with the apps' code cold, and the digitizer's own latency under the pen.
