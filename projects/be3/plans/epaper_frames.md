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

Steps 5 to 13 are what the method above found over every gesture listed, on a release build
headless at the PineNote's size (936 × 1248 points at 1.5), each gesture's second recording. What
met its targets: ink and eraser (every sample inked in the frame that delivers it), pinching and
panning a canvas, scrolling by finger, typing, pasting, the editors' menus, Quick settings,
closing the keyboard, and a text's scroll position across a restart.

5. **The picker blanks the screen.** Picking "New in My files…" draws one frame with nothing on
   the whole screen, the desktop's bars included, and the next draws it all back (47096 px drawn
   heavily twice, 110 to 140 ms apart), on any display and not only e-paper. The picker then says
   "New in Untitled" until its location's name arrives. Done when: a host test finds the session
   in every frame while the picker opens, and the picker's first frame names its location.
   Crates: be-root, be-sdk-root, be-app-workspace (`picker`).
6. **Only a field a person touches raises the keyboard.** A field focused as its view opens raises
   the on-screen keyboard over what the person came for, as a second heavy update of most of the
   screen: the Apps panel (its search; the keyboard hides every program), More blocks (its
   search), a new session, an import and switching to Files (Filter files), and switching to a
   text's tab. Reported: `twice` and `short-lived` over 50580 px 163 ms apart for the Apps panel,
   over 14132 px for More blocks. Done when: a host test opens each of them by touch with no
   keyboard attached and sees no on-screen keyboard until the field is tapped. Crates:
   beui-keyboard, be-root, be-app-desktop, be-app-file-tree, be-app-workspace.
7. **An opening editor draws once.** Making a text or a canvas draws 13 heavy updates in about 2.5
   s, importing an image up to 20, and showing a chat again 6: an empty pane, "This block is
   loading…" (be-sdk-shell), "the block's editor is opening" (be-host-blocks), an empty pane again,
   the header's buttons in two or three pieces, then the editor's own bars. A new session does the
   same for its side pane (13 heavy updates). Done when: opening a new and an existing block of each
   kind draws nothing between the last state and the editor's first frame with its header whole.
   Crates: be-sdk-shell, be-host-blocks, be-app-workspace, be-root.
8. **Hidden editors are kept.** The side pane's editors (Files, Settings) and a chat are opened
   again at every switch to their tab, through step 7's whole chain (4 to 6 heavy updates each
   time), while a text's and a canvas's are kept and draw once. Crates: be-app-workspace,
   be-sdk-shell.
9. **A loaded editor's tab stays its block's.** Once a text, a canvas or an image has loaded, its
   tab takes the program editors' icon and loses its close button, and tapping its row in Files no
   longer brings the tab forward. A chat's tab keeps both, and its row works. Crates:
   be-app-workspace, beui-dock, be-sdk-shell.
10. **Renaming ends once.** Enter in a renamed row draws 4 or 5 heavy updates: the typed name, the
    row out of its field, the keyboard closing, the name again with its new weight, then the tab
    (`twice` and `short-lived` within 122 ms). Crates: be-app-file-tree, be-app-workspace.
11. **A wheel's step and a raised window settle once.** Each wheel turn over a text redraws the
    pane heavily two or three times (about 122000 px each, 66 to 106 ms apart): the panel should
    take a wheel's scroll as it takes a finger's, fast until it ends. Raising a window from its
    chip draws the window, then the window behind and the chips, then the keyboard. Crates:
    beui-platform-drm (`epaper.rs`), be-tool-drive (`epaper.rs`), be-app-desktop.
12. **A hovering pen draws nothing.** With a drawing tool picked, the canvas draws the tool's badge
    beside the hovering pen, a heavy update for every sample (about 800 px each), and leaves it on
    the page when the pen lifts. With Select it draws nothing. Crates: be-app-infinite-canvas.
13. **A session fills the screen and comes back as it was.** A new session opens as a floating
    window of 776 × 640 points on the 936 × 1248 screen, and a restart shows a session's first tab
    rather than the one shown before. Crates: be-app-desktop, be-app-workspace, beui-dock-state.

Only a device can tell how these look and how long they last: the panel's waveform times and
ghosting, whether its own slower refresh merges two updates recorded here apart, frame times on
its CPU and GPU with the apps' code cold, and the digitizer's own latency under the pen.
