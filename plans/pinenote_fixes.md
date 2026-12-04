# PineNote fixes: what flashes, what lags and what breaks under `--desktop` on e-paper

Depends on: none.

Found by running be-host headless as the PineNote's session runs it (`:dev -- --desktop
--size=936x1248@1.5`, the device's profile set to E-paper tablet) and reading each gesture back
with `drive record` and `drive epaper` (guides/running/drive.md). The panel draws a frame fast
(dithered black and white) while anything animates or input is held, and in the slow four-grey
waveform otherwise (guides/pinenote.md, E-paper); a four-grey update flashes, so the same place
drawn that way twice in a row, or a state drawn and replaced a frame later, shows as flicker.

## Targets

Each is checked with `drive record` around the gesture and `drive epaper` on a release build
with the apps' code warm (record the gesture twice and read the second):

- **One heavy update per change.** A gesture that ends in a new state reaches the panel as at
  most one four-grey update of each area it changes: `drive epaper` reports no `twice` and no
  `short-lived` problem. Fast frames and their one settle are fine.
- **No state that should not exist.** No placeholder, half-built header or old value is drawn
  between the state before and the state after.
- **Ink at the pen.** Ink covers each pen sample in the frame that delivers it: `frames until
  inked` all `after 0`. Today, in release and warm, half are inked one frame later (the canvas
  app's round trip), the longest 22 ms headless.
- **Nothing drawn for a hovering pen.**
- **Testable headless.** Everything here can be shown and checked in `:dev` and in tests.

## Flashes (four-grey updates drawn twice or drawn over)

1. Opening an editor draws its placeholders one after another: blank, "This block is
   loading…" (or "Settings are loading…"), "the block's editor is opening", blank, then the
   content: about four heavy updates of the same area in under half a second. It happens on
   every newly opened block and on every switch of the side pane's tabs (Files and Settings),
   whose editors are opened again each time rather than kept. Wanted: keep the side pane's
   editors, and show the last state (or nothing) until the editor's first frame, never a chain
   of placeholders.
2. While the side pane's editor loads it paints no background, so the window behind it (a
   floating Canvas window's tool bar) shows through for a frame. Same cause as 14 below.
3. An editor's header settles in pieces: More appears, then Undo and Redo, then the tab's icon
   and close buttons change (13), each its own heavy update of the tab row.
4. Renaming a block in the files pane: after Enter the row shows the old name, greyed, for one
   frame before the new one.
5. Pasting into a long text scrolls to the caret in two steps (line 139 at the top, then 140),
   two whole-pane heavy updates.
6. A hovering pen redraws the pointer. beui-platform-drm draws the pointer sprite itself and
   moves it on every `TabletToolAxis` and `TabletToolProximity` (`place_pointer` in
   `runner.rs`); hovering is not held, so each move is a heavy update of the cursor's area,
   drawn over ~90 ms later. The pen's lift redraws it heavily again after the settle. Wanted: a
   pen draws no pointer (the pen is the pointer), on e-paper at least.
7. Picking "New in My files…" closes the menu (fast), the settle redraws its area in four greys,
   and the block picker opens heavily over the same area moments later.
8. The Apps panel draws every program icon, then draws them again ~260 ms later.
9. A scroll view's scroll bar fades out ~800 ms after a finger scroll ends, an update of its own.
10. Bringing a desktop window to the front draws it, then the window behind it changes again.
11. Each mouse wheel step redraws the whole pane heavily (a wheel is neither held nor animating).
    Less important on the PineNote, which has no wheel.

Finger scrolling, two-finger pan, pinch zoom, the eraser and typing each draw fast and settle
once; the text caret does not blink on e-paper.

## Functional bugs

12. A new Canvas, and an imported file, open in a floating window of their own behind the
    session's window, while a new Text block opens in the session's own pane. The new block
    should open where Text does, in front.
13. An open text block's tab, once its editor has loaded, takes the program editors' icon
    (`ICON_APP_WINDOW`, `programs.rs` in be-host-desktop) and loses its close button and the
    pane's close button. Suspect: the text block's plain-file form matches a program's
    `.desktop` entry and the tab reads that editor's descriptor.
14. A window whose editor cannot open ("no app edits the block's type") paints no background:
    the window behind shows through its body.
15. A `.epub` file block does not open in a program whose `.desktop` entry lists
    `application/epub+zip` (tried with zathura standing in for KOReader, `*.epub` in
    shared-mime-info's globs): it says "no app edits the block's type", after a restart too and
    when opened from the files pane, though the program is listed in Apps. This is how books
    reach KOReader (guides/desktop/linux.md, Files opened in programs).
16. The text editor's scroll position was not kept across a restart (it showed line 139, and
    came back at line 78).
17. On an E-paper tablet the canvas starts with the Select tool, so a first pen stroke draws a
    selection box. The pen should draw by default there.
18. Importing a file, or switching to Files, focuses Filter files, which on the PineNote can
    bring up the on-screen keyboard; Filter keeps its focus border while the editor holds the
    caret.

## Looks

19. No line is drawn between the side pane and the editor pane: the splitter
    (`dock.splitter.joined:…/workspace`) is there but invisible.
20. The canvas's top-left tool bar (hand-drawn, vector, grid) has no gap between its buttons,
    unlike the other tool bars.
21. The empty canvas's hint has no backing, so the dot grid runs through its letters.
22. The E-paper theme still shows coloured file icons (orange My files, pink text, yellow
    canvas).
23. The text editor's input is 12 px taller than its pane and runs under the formatting bar; its
    first and last visible lines are faded grey, which reads as ghosting on e-paper.
24. A new session opens as a floating window smaller than the screen rather than filling it.

## Tooling

25. The headless platform never reports whether a keyboard is attached
    (`beui-platform-headless`'s `platform.rs`; beui-platform-drm calls
    `reports().keyboard_attached`), so the on-screen keyboard cannot be tried in `:dev`: the
    Status bar's keyboard button does nothing. Add a headless option that reports no keyboard
    and a touchscreen, as the PineNote does, so `:dev` and tests can show and type on it.
26. For a pen or finger, drive with `tap` and `pen`, not `click`: `click` moves a mouse there
    first, and its hover draws states a finger never makes.
