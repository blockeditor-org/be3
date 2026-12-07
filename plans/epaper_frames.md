# E-paper frames: what flashes, lags or breaks on the PineNote under `--desktop`

Depends on: none at the plan level; see each step.

The PineNote's panel draws a frame fast (dithered black and white) while anything animates or
input is held, and in the slow four-grey waveform otherwise (guides/pinenote.md, E-paper). A
four-grey update flashes, so the same place drawn that way twice in a row, or a state drawn and
replaced a frame later, shows as flicker. This plan finds every such frame, every lag and every
bug a person meets on the PineNote's session, and fixes them, on the root be-host runs once its
own UI is gone (plans/host_as_platform_adapter.md: be-host's `src/ui` and `src/compositor` are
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

Run be-host headless as the PineNote's session runs it, in release:
`./scripts/buck run -m release //crates/be-host:dev -- --desktop --size=936x1248@1.5`, with the
device's settings profile set to E-paper tablet (the class the PineNote's panel gives it,
`be_block::DeviceClass::EpaperTablet`: E-paper theme, instant motion). Drive each gesture with
`tap`, `touch` and `pen`, not `click`, which moves a mouse there first and draws hover states a
finger never makes. Around each gesture, `drive record start DIR` / `record stop`, then
`drive epaper DIR [--strips]` (guides/running/drive.md). Record each gesture twice and read the
second, so the apps' code is warm.

Gestures to cover at least: opening a new and an existing block of each kind (text, canvas,
chat, a file opened in a program), switching the side pane's tabs, renaming in the files pane,
the editors' menus and the block picker, the desktop's Apps panel and Status bar, bringing a
window to the front, the on-screen keyboard (step 3), typing and pasting into a long text,
scrolling (finger, wheel), pinch and pan, a pen stroke and the eraser on a canvas, a hovering pen,
importing a file and a `.epub` reaching a reader program (guides/pinenote.md, Reading books), and
a restart keeping view state.

## Steps

1. **A pen draws no pointer.** beui-platform-drm draws the pointer sprite itself and moves it on
   every `TabletToolAxis` and `TabletToolProximity` (`place_pointer` in `runner.rs`, for pen
   input too while gated); hovering is not held input, so each move is a four-grey update of the
   cursor's area, and the pen's lift redraws it again after the settle. A pen moves no drawn
   pointer (the pen is the pointer), on e-paper at least; a mouse still does. Done when: a test in
   beui-platform-drm shows a pen's axis and proximity events leave the drawn pointer where it was.
   Crates: beui-platform-drm.
2. **The canvas's pen draws by default on an e-paper tablet.** The canvas starts on the Select
   tool (`Tool::Select` in be-app-infinite-canvas's `state.rs`), so a first pen stroke draws a
   selection box. On an E-paper tablet's profile a pen draws from the start. Done when: a test
   with the E-paper tablet's settings strokes with a pen and gets ink. Crates:
   be-app-infinite-canvas.
3. **A headless PineNote.** The headless platform reports no keyboard
   (`beui-platform-headless`'s `platform.rs` never calls `reports().keyboard_attached`, which
   beui-platform-drm does), so the on-screen keyboard cannot be tried in `:dev`: the Status bar's
   keyboard button does nothing. Add a headless option that reports no keyboard and a
   touchscreen, as the PineNote does, and one that makes the device class an E-paper tablet (be-host
   reads it from `display::epaper()`, `device_class` in `main.rs`), so `:dev` and tests start as
   the PineNote's session does without setting the profile by hand. Done when: a host test opens the
   on-screen keyboard from a tapped field and types on it; guides/running/drive.md and
   guides/pinenote.md name the options. Crates: beui-platform-headless, be-host.
4. **Looks on e-paper.** Each with a painting under the E-paper theme:
   - No line is drawn between the side pane and the editor pane: the workspace dock's splitter
     (`dock.splitter.joined:…/workspace`) is there but invisible. Check it under the root first.
   - The canvas's mode bar (prototyping, vector, raster; `ModeBar` in
     be-app-infinite-canvas's `mode.rs`) puts its buttons in a `List` with no spacing, so they
     touch, unlike the tool bar's.
   - The empty canvas's hint (`Hint` in be-app-infinite-canvas's `overlay.rs`) has no backing,
     so the dot grid runs through its letters.
   - The files pane shows its rows' icon colours (`icon_color`, as `TextColor::Custom`, in
     be-app-file-tree's `icons.rs` and `ui.rs`) under the E-paper theme too: orange My files,
     pink text, yellow canvas. The E-paper theme shows them as plain text colour.
   - A scroll's faded edges (`fade_edges` in beui-components-unstyled's `scroll.rs`) fade the
     text editor's first and last visible lines to grey, which reads as ghosting: the E-paper
     theme fades no edges. The text editor's input was also 12 px taller than its pane and ran
     under the formatting bar: check it under the root.
5. **Measure under the root.** Depends on: plans/host_as_platform_adapter.md, step 16, which
   deletes be-host's `src/ui` and `src/compositor`. Run the method above over every gesture
   listed, and write what fails the targets into this plan as steps, one per cause, each with its
   gesture, what `drive epaper` reported and the crates it likely touches. Before the switch, the
   own UI showed these, which the measurement should look for first: an opening editor drawing a
   chain of placeholders (and the side pane's editors opened again on every tab switch rather
   than kept); a view with no editor, or one still loading, painting no background so the window
   behind shows through; an editor's header settling in pieces; a renamed row showing its old
   name for a frame; a paste scrolling to the caret in two steps; a menu closing and the picker
   it opened drawing heavily over the same area; the Apps panel drawing its icons twice; a
   scroll bar fading out as an update of its own; a window brought to the front changing the one
   behind it again; each wheel step redrawing the pane heavily; a new canvas or imported file
   opening in a floating window behind rather than in front, as a new text does; a text's tab
   taking the program editors' icon and losing its close buttons once loaded; a `.epub` that a
   listed reader program's `.desktop` entry takes saying no app edits it; the text editor's scroll
   position lost across a restart; importing or switching to Files focusing Filter files (which
   brings up the on-screen keyboard); a new session opening as a window smaller than the screen;
   and half the pen's samples inked a frame late (the canvas app's round trip). Done when: this plan
   lists the fixes as steps.
