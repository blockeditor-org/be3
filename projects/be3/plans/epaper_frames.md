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
do so for the gestures below, the thorough ones over seeds. A step adds its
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

7. **An opening editor's first frame is whole.** Under a fixed order, opening a text, a canvas or a
   chat draws once (the tests above hold it, a canvas and a chat over seeds). Left:
   - **A text opens in two frames in some orders of its apps' steps**: its tab, then the editor (seed 2
     of the seeded test, with the opening judged there). Done when: `work_in_a_text` judges it.
   - **Live, an opening shows in pieces**: the tab, its More button about 100 ms later, then a text's
     or a canvas's header and its tool bar in a frame or two. Over two runs of 18 openings (a release
     build on lavapipe, 700 × 800, six each of a text, a canvas and a chat, counting the press) a
     text changed the picture 5.2 and 5.5 times, a canvas 5.3 and 5.8 and a chat 5.0, with 14 and
     4 problems: a run's count of problems swings that much by itself, so compare the pictures. After
     the editor's first word come three rounds between it, the session and the desktop, one of which
     has the desktop lay out for about 24 ms of CPU; without a GPU, drawing the pictures before it
     fills the rest. The way to whole is fewer rounds and a cheaper layout: first find what of that
     layout is laid out again though nothing in it changed. No frame waits for an opening: everything
     else in the window, input included, would wait with it, and up to 100 ms of that merged pictures
     only for a chat (3.2 to 3.5). If the slow display needs a wait, it belongs where a frame goes to
     that display. Done when: opening an existing text in a session, live, changes the picture twice at
     most, the tab and then the editor whole.
   - **Making a block draws twice**: the picker closes, then the tab shows. A text or a chat takes nine
     passes of the root, one more than a frame has (`ROOT_PASSES`, be-host's root.rs), a canvas so in
     some orders. Done when: the seeded gesture tests judge each made, within the eight.
   - **A view open already that takes another size is drawn at the old one first**: More blocks'
     card shows for a frame before its placer hears its size.
   - **What is chosen in a menu shows a frame after the menu closed**, under `--desktop`: New in My
     files… closes its sheet, draws a frame without it, and only then opens the block picker's, and
     a type chosen there draws one before its editor.
   - **Importing a picture** takes 4 to 7 heavy frames.
10. **A raised window's grip draws once.** Raising a window from its chip draws each area once but
    its tab bar's grip, which is drawn as focused and a frame later as not, once the dock inside
    the window has the keyboard. Done when: `drive epaper` reports no problem for it. Crates:
    beui-dock-host, be-app-desktop. The grip of a session's empty pane does the same as a block
    opens there: grey with the tab, black once its editor has the keyboard.
    With it, add opening a text in a desktop's session to `on_e_paper_the_desktops_…`: this grip is
    all that draws twice there.

Only a device can tell how these look and how long they last: the panel's waveform times and
ghosting, whether its own slower refresh merges two updates recorded here apart, frame times on
its CPU and GPU with the apps' code cold, and the digitizer's own latency under the pen.
