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

4. **Looks on e-paper.** With a painting under the E-paper theme:
   - A scroll's faded edges (`fade_edges` in beui-components-unstyled's `scroll.rs`) fade the
     text editor's first and last visible lines to grey, which reads as ghosting: the E-paper
     theme fades no edges. The text editor's input was also 12 px taller than its pane and ran
     under the formatting bar: check it under the root.

The steps from 5 on are what the method above found over every gesture listed, on a release build
headless at the PineNote's size (936 × 1248 points at 1.5), each gesture's second recording. What
met its targets: ink and eraser (every sample inked in the frame that delivers it), pinching and
panning a canvas, scrolling by finger, typing, pasting, the editors' menus, Quick settings,
closing the keyboard, and a text's scroll position across a restart.

7. **An opening editor draws once, and a hidden one is kept.** Making a text or a canvas draws 13
   heavy updates in about 2.5 s, importing an image up to 20, and showing a chat again 6: an empty
   pane, "This block is loading…" (be-sdk-shell), "the block's editor is opening"
   (be-host-blocks), an empty pane again, the header's buttons in two or three pieces, then the
   editor's own bars. A new session does the same for its side pane (13 heavy updates), whose
   editors (Files, Settings), like a chat, are opened again at every switch to their tab, while a
   text's and a canvas's are kept. Done when: opening a new and an existing block of each kind
   draws nothing between the last state and the editor's first frame with its header whole, and a
   switch to a tab shown before draws one heavy update. Crates: be-sdk-shell, be-host-blocks,
   be-app-workspace, be-root.
8. **Renaming ends once.** Enter in a renamed row draws 4 or 5 heavy updates: the typed name, the
   row out of its field, the keyboard closing, the name again with its new weight, then the tab
   (`twice` and `short-lived` within 122 ms). Done when: `drive epaper` reports neither for a row
   renamed with the on-screen keyboard. Crates: be-app-file-tree, be-app-workspace.
10. **Raising a window draws once.** Raising a window from its chip draws the window, then the
    window behind and the chips, then the keyboard. Done when: `drive epaper` reports one heavy
    update of each area it changes. Crates: be-app-desktop.

Only a device can tell how these look and how long they last: the panel's waveform times and
ghosting, whether its own slower refresh merges two updates recorded here apart, frame times on
its CPU and GPU with the apps' code cold, and the digitizer's own latency under the pen.
