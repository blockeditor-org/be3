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

Host tests hold what is done: `HostTest::settles_at_once` (projects/be3/guides/testing_a_gui.md)
fails when a gesture on the e-paper tablet would flash, and the `on_e_paper_…_is_drawn_once` tests
do so for the gestures below that open nothing, the thorough ones over seeds. A step adds its
gestures to them. To find more, by hand:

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
met its targets is in the tests above, except a text's scroll position across a restart and
bringing a window to the front, which no test judges.

7. **An opening editor's first frame is whole.** Its body stays empty until that frame, and one
   in a hidden tab is kept, so a switch of tabs draws once. But a text or canvas in a session
   changes the picture seven or eight times as it opens, over about two seconds, on any display,
   as each piece is asked for once the one before is answered:
   - the session opens the tab, with an empty body, and its header's More button;
   - a loading bar shows once 300 ms have passed (`LoadingPane`);
   - the app says its menu (`say`), whose Undo and Redo the session shows in its header;
   - the app reads its dock's saved layout (`docked/saved.rs`) and only then says its dock, with
     its layout commit; the dock joins the session's, which moves the menu to the tab, and for a
     frame it shows in both places;
   - the app draws its first frame, at the size of the body with no tool bar;
   - it lays its tool bar out, whose size the session then hears (`tell_docks`);
   - the session lays the body out beside the bar, and the app draws it again at that height.

   Opening a child hands it at once what it now asks for in turn: its dock's saved layout, its
   place in the dock and the size of its body, with the bar it had. It answers with its menu,
   its undo state, its dock and its tool bar's size in the commit of its first frame, so that frame
   is whole, and what can only come later comes in one frame. Nothing is held back by a time
   limit, which would delay every opening and flash past the limit all the same. Done when: opening
   an existing text in a session changes the picture twice at most, the tab and then the editor
   whole. Crates: be-sdk-api, be-sdk, be-sdk-app-host, be-sdk-root, be-root.

   Under a stopped clock, in process, making or opening a text, a canvas or a chat takes 2 to 5
   heavy frames under seeds 1 to 5, and importing a picture 4 to 7. The same cause shows in two
   smaller openings, which land with it:
   - under `--desktop`, choosing New in My files… in a session closes the menu's sheet, draws a
     frame without it, and only then opens the block picker's;
   - More blocks' card (`picker.more`) is drawn for a frame at the menu's size under seed 5: that
     it is a card (`editor-state.card`) and its size (`laid-out`) reach its placer apart.
10. **A raised window's grip draws once.** Raising a window from its chip draws each area once but
    its tab bar's grip, which is drawn as focused and a frame later as not, once the dock inside
    the window has the keyboard. Done when: `drive epaper` reports no problem for it. Crates:
    beui-dock-host, be-app-desktop.

Only a device can tell how these look and how long they last: the panel's waveform times and
ghosting, whether its own slower refresh merges two updates recorded here apart, frame times on
its CPU and GPU with the apps' code cold, and the digitizer's own latency under the pen.
