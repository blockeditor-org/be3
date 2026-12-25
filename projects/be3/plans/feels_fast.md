# The app feels fast

Depends on: none.

A person never waits for the app to answer, whatever they do and however much they keep in it.
`./scripts/buck run //projects/be3/crates/be-tool-bench:suite -- run app-gestures` measures it: be-host and a
be-server 30 ms away, each gesture the first time and again, in a small and a large block of each kind
(projects/be3/guides/performance.md). Bad frames (one that shows the wrong thing for a moment) are not this
plan.

## Targets

| What | Target |
| --- | --- |
| Input is answered | in the frame that takes it, or the next |
| The longest step of an app, or frame of the host | 8 ms of CPU, 16 ms in a large block |
| Opening something small | 100 ms again, 250 ms the first time (its app's code is cold) |
| Opening something large | its first screen in 200 ms, and nothing blocks while the rest comes |
| The network | nothing waits for it that this device can show itself |
| Idle, whatever is open | no frames and no CPU |
| Power | what an action costs in CPU, over every thread of be-host, is counted beside its time; nothing wakes that shows nothing |

A step is every app's of one kind: while the stack's one thread is in a long step, no app reads or
writes a block, so its steps matter most.

## The core

What comes first, before anything else in the app: the Linux desktop, the workspace UI, text, the canvas,
and a deterministic game inside a canvas. They are to be as smooth, fast and sparing of power as they can
be while they run in wasm, each app apart from the others: a cost that comes from that is made smaller,
not avoided by moving code out of its app.

Three ways of using them are measured whole, as a person goes through them, not only a gesture at a time.
Each is a scenario of the suite beside `app-gestures`, and gives for each action when it was answered, its
longest step and frame, the frames drawn, the CPU it took, and the wakeups in a minute of nothing:

1. **Notes on a phone.** be-host on Linux at a phone's size, with touch and the on-screen keyboard: start,
   the list, open a note, type a page, scroll it, search, go back, the app put away and brought back,
   offline and on again. No emulator is needed; what only a device shows (its compositor, its battery)
   is left out. A phone's cores are slower than the test machine's, so CPU counts for more than time.
2. **The desktop to live in,** on an ordinary machine and at the PineNote's size and with its display:
   windows and tabs dragged, docked, split, resized and switched between, the Apps panel, several displays,
   a program's window beside the apps', an hour of it left alone.
3. **One board that only grows.** A canvas that gets shapes, pictures, texts, notes and games day after day: open it, pan and zoom from
   near to far, draw, add, move many, play a game in it while the rest stands still. What is out of view
   costs nothing, so each action costs the same at 100, 10,000 and 100,000 things.

Dragging a tab about and docking it has not been measured yet: a drag's frames draw the dock and what is
dragged, no app lays out or draws until something it shows changed its size, and a drop is whole in one
frame.

## Measured

Milliseconds on a 4-core VM without a GPU, first / again. *Shown* is when what was asked for is on
screen, *step* the longest step of an app. Small is 1 KB of text, 100 shapes, 20 rows, 20 messages or
10 blocks; large is 1 MB, 10,000 shapes, 10,000 rows, 10,000 messages or 5,000 blocks. Bold misses its
target.

| Gesture | Small | Large |
| --- | --- | --- |
| Open a text: shown | **487** / **127** | 196 / 137 (step **29** / **27**) |
| Open a canvas: shown | **496** / **189** | **1,636** / **1,387** (step **634** / **505**) |
| Open a database: shown | **475** / **189** | **486** / **459** (step **77** / **63**) |
| Open a chat: shown | **324** / **176** | **255** / **224** (step **43** / **44**) |
| Go into a folder: shown | 66 / 15 (step **21** / 8) | **260** / 43 (step **303** / **149**) |
| Type in a text: answered | 9 / 6 | 15 / 12 (step 14 / 11) |
| Undo there | 16 / 19 | **29** / 14 |
| Ctrl+End there | 29 / 13 | **21** / 10 (step **18** / 8) |
| Select all there | 16 / 20 | **25** / **23** (step **19** / 15) |
| Paste 1,000 lines there | **37** / **31** (step **32** / **26**) | **46** / 19 (step **40** / 15) |
| Scroll a text | 8 / 4 | 12 / 8 |
| Scroll a canvas | 4 / 2 | 4 / 4 |
| Scroll a database | 3 / 2 | 7 / 4 |
| Scroll a chat | 3 / 3 | 4 / 3 |
| Select a shape | 20 / 7 (step 11 / 1) | **36** / 4 (step **29** / 1) |
| Drag a shape | 7 / 7 (step 4 / 2) | 6 / 11 (step 2 / 2) |
| Undo the drag | 9 / 2 | 9 / 2 |
| Search a database, a letter | 5 / 3 | 7 / 5 |
| Type in a cell | 4 / 3 | 2 / 2 |
| Enter a cell | 5 / 4 | **28** / **26** (step **26** / **24**) |
| Type a message | 4 / 3 | 2 / 2 |
| Send it | 4 / 2 | 2 / 2 (step **18** / **17**) |
| Resize the window: settled | 13 / 11 | 16 / 13 |

| Elsewhere | |
| --- | --- |
| Start again with all of this in the account, its import sent but not indexed yet: its folder and canvas shown | **3,264–3,605** in three runs (everything indexed 19,639–20,458) |
| Close it in the first second of that: gone | **252–1,177** in three runs |
| Import a file of 5,000 blocks and 10,000 messages: shown | **15,232** (settled 42,137, step **7,718**) |
| Switch between a large text and a large canvas: shown | 31 / 29 |
| Open the settings: settled | **357** / 22 |
| Open the palette: shown | 33 / 20 |
| Type in it | 3 / 4 |
| Open the New menu: shown | **92** / **126** (step **67** / **66**) |
| Drag the splitter: settled | 126 / 117 (step **45** / 7) |
| Filter the files, in a folder that holds the large one | **55** / **26** (step **52** / **24**) |
| Type to find a row in that tree: step | **72** |
| Move a window: longest frame | 5 |
| Idle with nine tabs open | no frames, no CPU |

150 ms away, every one of these is as fast as 30 ms away, and offline too (by hand: a text opened and shown
again in 28, the New menu in 108).

Not measured yet: unlocking, dragging between apps and a chat message arriving.

## Steps

In the order a person notices them. Each lands with a test that holds it by a count (rows built, nodes
laid out, commits written, steps taken), never by time.

### 1. Starting again shows what this device holds at once

Started again with a large canvas open, the app shows its folder and the canvas after 3.3–3.6 s, while the
store indexes what was imported for another 16 s.

- Find what the first screen waits for, and show it from what this device holds.
- A new session writes its dock's layout twice as it starts, empty and then with the files: once
  costs a round less.
- Hold: the calls answered before the first listing is, which do not grow with what waits.

### 2. Opening anything is under 100 ms again

Opening a small block again takes 127–189 ms, of which its app's longest step is 19–24 ms; the rest is
rounds between the root, the host, the stack and the app, one after another. Bad frames in the same
openings are being taken out separately; this step takes out the waiting.

The rounds of opening a document again from the files, one after another, as the root's passes take
them under a stopped clock (four for a text or a canvas, five for a chat; be-host-tests'
`opening_a_document_again_takes_few_passes_of_the_root` holds them at seven, one of them the empty
frame after):

1. The files ask the stack to open the block, and the workspace hears it from the stack.
2. The workspace adds the tab and declares its dock; the root's dock hosts it and asks for the
   tab's body, in which the workspace places the block; the root asks the stack which app edits
   it (`editor-of`), then grants that app its line to the stack and has the stack open the editor on
   it, both at once; and the app lays out its first view, still without content.
3. The stack sends the app the block's content; the app declares its own dock, which the workspace
   joins to its own; the root's dock hosts what it joined and asks the workspace for four more
   bodies; the workspace places the app's in them; and the app hears where its dock went and draws
   its tab and bars there. The placer hears of the child's state (`child-statuses`) through the stack.
4. The root draws what came of the last answers. A chat asks for its log's newest page once its
   content is there, one pass more: what this device kept of it, or the server's where it kept
   none.

The root's own dock costs no pass of its own: it hosts what is declared, places its bodies and asks for
them in the settle that hears it (`Root::place_dock`), and the workspace draws them in the same pass's
next round of app frames, which it cannot sooner, as it does not know their sizes.

- Ask for together what is known at the click: the app (`editor-of` with what lists the block), the
  block's content, its session state, its settings, its view.
- The New menu (92 / 126, a step of 67) and the settings (357 the first time) are openings too: find what
  their first pictures wait for or build.
- Hold: the calls to the stack from the click to the first picture.

### 3. A large list or table touches only what changed

Entering a cell takes 25 ms among 10,000 rows and 3 ms among 20, and opening it takes 450 ms: every
row is read, filtered, sorted and counted again for each.

- First, `watch_blocks` sends the blocks that changed, by id, not the whole listing whenever a block of
  it changes (`offer` in projects/be3/crates/be-host-blocks/src/serving.rs).
- A folder of 5,000 is a step of 303 ms in the file tree or the stack to go into, 149 ms the next
  time, and 52 ms to filter: every row is made again for each.
- Hold: rows read when a cell of one is entered, and blocks sent when one of a listing changes.

### 4. Opening a large canvas does not stop the app

Only the shapes near the view are built (the decision the_canvas_builds_only_what_is_near_the_view.md),
but opening 10,000 still takes a step of 290–400 ms, as every shape is read into the grid in it.
Select all takes 150 ms in one step, moving them all 440, undoing it 350, and zooming out over them 140.

- Draw the first screen before the rest is read into the grid, and give the thread back between rounds.
- Copy, for a change to many shapes, only what differs of each.
- A block that is out of view is let go of, so a game being played or a video restarts when it comes
  back. One that a person used stays, hidden and asked for no frames: the root says which were used,
  and be-sdk-root keeps an editor placed `ChildMode::Hidden`, as it does a program's window.
- `./scripts/buck run //projects/be3/crates/be-app-infinite-canvas:example-canvas-bench -- open` is the
  measure. Hold: shapes read in the step that opens it do not grow with the canvas.

### 5. An import and an upload do not hold the stack

One step reads, signs, seals and commits the whole import (2.5 s with 10,000 messages, 7.7 s with
5,000 blocks as well), an SQLite commit with its fsyncs for each block or message, and no app gets an
answer until it ends.

- Write what a round of the import makes in one commit, and give the thread back between rounds of a
  few milliseconds.
- The store's one thread serves every app, so all its long work gives it back every few milliseconds:
  the import, sealing and sending what waits (a commit for each block), reading a large block for the
  search index and merging the index's segments. Find any other by its longest step.
- What this device imports is indexed only as the next start's catch-up lists it, so until then no
  search finds it. Index it as it is imported, like any other edit.
- Closing waits for the step the store is in, so how long it takes varies with what that is.
- The server tells a device of its own creations (`Event::Roots`), so each block made at the top
  lists the whole top level again: leave out the connection that made the change.
- Hold: commits per 1,000 imported blocks, and the most blocks one step takes.

### 6. A long upload is not an error

The server takes 1,200 log entries a minute from an account, so a chat imported with 10,000 messages
uploads for over eight minutes, and says meanwhile that a change "could not be sent yet". An
importing device sends its entries in one call that counts once, or the sender waits without calling
it a problem.

### 7. The first gestures in a large text

Undo, Ctrl+End, select all and a paste take 21–46 ms the first time in 1 MB, and select all 23 ms every time.

- Hold: lines measured for each.
