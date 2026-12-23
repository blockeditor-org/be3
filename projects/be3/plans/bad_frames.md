# Bad frames: what flashes, lags, jumps or breaks, on e-paper and on ordinary displays

Depends on: none at the plan level; see each step.

A person should see the state before, the state after, and between them only what leads from one to
the other. **A bad frame shows something that was not there before, does not stay, and is not on
the way**: a blank or half-built body, a placeholder or an old value, an item in two places or in
neither, a size or a name that arrives late and moves what is looked at. What counts as on the way
is all that differs between displays:

- on e-paper, nothing but what is drawn fast while input is held: each four-grey update flashes, so
  an area changes once;
- on an ordinary display, an animation: a fade whose values go one way, and a place that moves one
  way without a stop or a step back, and ends where the settled picture has it. A frame drawn in
  which nothing changes is bad too.

One check holds both: `HostTest::settles_at_once` records each frame of a gesture and judges it for
the display the host shows (projects/be3/guides/testing_a_gui.md, What a panel would flash).

## On e-paper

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

1. **The check judges an ordinary display too** (be-tool-drive's `epaper`, beui-layer-drive's
   `record`), light and dark, with a mouse and with touch, at a phone's and a desktop's size.
   Animations are told from flicker by what is drawn, never by leaving a gesture out:
   - of pictures: an area a frame changed that is as it was before within a few frames, whole, was
     flicker. Something that moves leaves the place it came from changed, so it is none;
   - of places: the recording keeps where each named item of the tree is in each frame. One that
     moves with no input held and nothing animating was shifted; one that turns back, stops on the
     way or ends in a jump is a bad animation; one there for a few frames only should not have
     been;
   - of moments: with the clock stopped, all that follows from an input belongs in one frame.
2. **It judges a person's gestures**, over seeds: those listed above, and restarting, bringing a
   window to the front, animated windows, moving and resizing windows and splitters, dragging
   between apps, opening and closing panels and dialogs, scrolling and flinging, someone else
   editing what is open, a slow server (150 ms) and none. Depends on: step 1.
3. **A button keeps no hover under a dialog it opened.** Between views or apps, the router does not
   look again under a resting pointer when a layer opens or closes over it. Fix it in the router.

The next are what the method above found over every gesture listed, on a release build
headless at the PineNote's size (936 × 1248 points at 1.5), each gesture's second recording. What
met its targets is in the tests above, except a text's scroll position across a restart and
bringing a window to the front, which no test judges.

7. **An opening editor's first frame is whole.** It is under a fixed order: making or opening a
   text, a canvas or a chat, and More blocks' card, each draw once (the tests above hold them,
   over seeds). Left:
   - **Live, an opening outlasts the time a frame is held** (`SETTLING_PATIENCE`,
     projects/be3/guides/apps/runtime.md) on a machine without a GPU, so it shows in two or three
     pieces: with no such limit, each opening was the tab and then the editor whole. Most of that
     time is `vello_gpu::Renderer::new`, which makes its pipelines anew for each view of each editor
     (`Vello::make` in beui-renderer-wgpu, about 75 ms on lavapipe, up to four times in an opening
     canvas). Make them once per device. Done when: opening an existing text in a session, live,
     changes the picture twice at most, the tab and then the editor whole.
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
