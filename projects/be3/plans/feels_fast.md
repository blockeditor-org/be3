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

What is done over and over (a letter, a splitter's move) is judged by the median and the 90th percentile of its
steps, as `app-letters` prints them, and not by the longest: that VM is shared, and the same arithmetic done 144
times, 100 ms apart, with no host running, took 8.4 ms at the median, 9.7 to 15 at the 90th percentile and 12.5
to 17 at most. A step that is far longer than those is work all the same (`HOST_BENCH_STEPS` prints the longest).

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

A drag's frames draw the dock and what is dragged, no app lays out or draws until something it shows
changed its size, and a drop is whole in one frame.

## Measured

Milliseconds, the least and most of three runs, for the first time / again, on a 4-core VM without a GPU
whose headless window draws at a display's 60 Hz (projects/be3/guides/performance.md). *Shown* is when what
was asked for is on screen, for what opens something, or its first change is, for the rest (settled, where
nothing changes that is waited for); *step* the longest step of an app; *CPU* what be-host spent, all its
threads together. Small is 1 KB of text, 100 shapes, 20 rows, 20 messages or 10 blocks; large is 1 MB,
10,000 shapes, 10,000 rows, 1,000 messages or 5,000 blocks.

| Gesture | Small: shown | step | CPU | Large: shown | step | CPU |
| --- | --- | --- | --- | --- | --- | --- |
| Open a text | 470–489 / 161–201 | 66–86 / 14–18 | 1,002–1,030 / 285–350 | 286–318 / 178–207 | 26–28 / 21 | 458–495 / 302–306 |
| Open a canvas | 522–629 / 214–226 | 59–61 / 18–21 | 2,110–2,222 / 658–714 | 1,723–1,783 / 1,330–1,366 | 580–595 / 457–477 | 2,368–2,480 / 1,795–1,827 |
| Open a database | 439–570 / 159–210 | 53–56 / 13 | 593–677 / 178–201 | 537–559 / 386–407 | 72–81 / 56–64 | 869–958 / 450–481 |
| Open a chat | 337–404 / 125–163 | 63–66 / 11 | 484–574 / 141–151 | 279–377 / 169–230 | 26–66 / 24–25 | 467–593 / 158–203 |
| Go into a folder | 67 / 36–52 | 21–22 / 8.6–11 | 83–92 / 31–42 | 268–291 / 53 | 256–269 / 24–27 | 852–917 / 52–64 |
| Type in a text | 9.6–16 / 6.4–9.4 | 7.9–13 / 4.6–6.1 | 65–168 / 35–135 | 12–13 / 12–13 | 10–11 / 10–11 | 73–85 / 50–61 |
| Undo there | 33–44 / 38–48 | 5.3–5.9 / 4.7–5.8 | 60–144 / 85–137 | 41–49 / 42–46 | 8.8–12 / 9.7–11 | 55–64 / 54–68 |
| Ctrl+End there | 22–36 / 36–39 | 2.4–2.6 / 2.6–3.3 | 25–70 / 23–56 | 22–39 / 10–11 | 19–32 / 8.2–8.7 | 113–142 / 43–87 |
| Select all there | 20–36 / 19–35 | 3.9–5.5 / 3.0–4.6 | 29–31 / 19–39 | 23–25 / 17–18 | 16–18 / 12 | 87–98 / 83–98 |
| Paste 1,000 lines there | 39–41 / 34–36 | 33–34 / 26–27 | 130–149 / 207–211 | 29 / 35 | 24 / 15–16 | 89–93 / 67–73 |
| Scroll a text | 6.7–8.1 / 3.4–4.4 | 4.2–4.5 / 1.8–2.2 | 40–48 / 22–58 | 10–12 / 5.4–7.2 | 8.4–9.5 / 3.7–4.2 | 37–57 / 26–32 |
| Scroll a canvas | 3.3–3.6 / 2.5–2.8 | 1.3–1.5 / 1.0 | 16–18 / 5.1–6.2 | 4.8–5.9 / 3.8–6.2 | 1.9–2.7 / 1.9–2.4 | 15–29 / 8.2–29 |
| Scroll a database | 3.6–4.9 / 2.7–4.2 | 2.8–3.1 / 1.3–1.9 | 25–35 / 14–17 | 7.3–7.9 / 3.5–4.5 | 5.2–5.3 / 1.8–2.4 | 24–26 / 13–37 |
| Scroll a chat | 3.5–21 / 2.6–3.1 | 1.0–1.4 / 1.1–1.5 | 16–20 / 14–21 | 20 / 2.8–3.2 | 0.7–1.2 / 1.3 | 13–19 / 13–17 |
| Select a shape | 35–42 / 35 | 12 / 0.8–1.2 | 40–47 / 11–15 | 51–53 / 19–35 | 6.0–27 / 1.8–1.9 | 29–106 / 35–54 |
| Drag a shape | 22–23 / 37–38 | 3.5 / 1.4–1.8 | 137–168 / 75–84 | 20–506 / 20–37 | 3.2–4.1 / 2.0–2.3 | 31–173 / 33–106 |
| Undo the drag | 60–61 / 32–60 | 3.1–3.3 / 2.5–2.8 | 48–61 / 27–38 | 4.0–62 / 33 | 2.2–3.9 / 0–3.3 | 26–58 / 5.0–30 |
| Search a database, a letter | 6.4–8.8 / 3.9–4.6 | 4.8–5.9 / 2.4–2.5 | 27–48 / 21–26 | 6.9–9.7 / 6.6–12 | 5.4–7.8 / 5.0–6.8 | 30–40 / 24–37 |
| Type in a cell | 5.2–7.1 / 4.4–5.0 | 3.4–4.6 / 2.0–3.0 | 15–40 / 13–24 | 3.7–27 / 3.6–34 | 1.9–25 / 1.9–31 | 14–76 / 8.9–97 |
| Enter a cell | 5.0–6.5 / 4.0–4.7 | 3.2–4.6 / 2.3–2.9 | 41–45 / 13–40 | 5.6–28 / 4.8–26 | 3.8–26 / 2.5–24 | 13–79 / 12–85 |
| Type a message | 3.4–3.9 / 3.1–4.1 | 2.0–2.2 / 1.4–1.9 | 22–28 / 18–23 | 3.3–3.9 / 3.1–3.4 | 1.7–2.7 / 1.6 | 18–41 / 20–39 |
| Send it | 4.2–5.8 / 2.6–3.3 | 4.5–4.6 / 2.8–2.9 | 33–34 / 22–25 | 3.4–5.7 / 2.8–4.1 | 3.6–5.3 / 3.3–3.7 | 22–31 / 21–25 |
| Resize the window over a text | 52–56 / 52–53 | 2.1 / 1.7–2.6 | 38–52 / 25–38 | 36–52 / 36–52 | 6.6–7.2 / 5.8–6.1 | 24–29 / 25–27 |

| Elsewhere on the desktop | Shown | step | frames | CPU |
| --- | --- | --- | --- | --- |
| Switch between a large text and a large canvas | 55–75 / 55–72 | 7.5–8.8 / 6.3–7.0 | 7–10 / 7–10 | 72–91 / 72–83 |
| Open the settings | 33–35 / 32–33 | 37–46 / 2.4–3.0 | 20–24 / 7–9 | 407–495 / 39–41 |
| Open the palette | 65–74 / 37–55 | 2.0–2.7 / 1.9–2.1 | 9 / 7 | 46–57 / 34–44 |
| Type in it | 5.6–7.0 / 5.9–6.2 | 0.4 / 0 | 4 / 4 | 11–12 / 9.8–14 |
| Open the New menu | 92–110 / 92–100 | 43–47 / 47–56 | 37–38 / 36–42 | 283–310 / 271–323 |
| Drag the splitter | 24–26 / 15–19 | 39–42 / 4.7–5.7 | 15–18 / 14–16 | 290–319 / 282–287 |
| Filter the files, in a folder that holds the large one | 53–62 / 25–30 | 51–59 / 22–27 | 19–21 / 7 | 161–185 / 40–45 |
| Import a file of 5,000 blocks and 10,000 messages | 16,054–19,549 (settled 42,760–48,716) | 8,141–9,012 | 3,189–3,209 | 26,579–29,967 |

- Started again with all of this in the account, its import sent but not indexed yet, it shows its folder
  and canvas after 2,874–3,087 and has indexed everything after 19,080–20,482.
- Closed in the first second of that, it was gone after 252–1,177.
- Left alone for a minute with nine tabs open, it drew 90–96 frames, its threads woke 328–346 times and it
  spent 301–307 of CPU time.
- A tab carried over a large text and a canvas, 90 moves: a move's frame took 3.3–5.0 (median), and the
  longest, as it is lifted, 8.6–19; its CPU was 980–1,900 for all of it. The longest frame of its drop took
  14–26, a text laid out at its new width, and 32–38 where it floats in a window of its own; a text that
  misses the frame shows at its old width until the next.
- The splitter moved between two texts: a move's frame took 12–15 (median), 17–19 at the longest, and
  1,360–1,910 of CPU for all 90 moves: both texts are laid out once at each move, in the one frame it
  draws, which is most of it (6–7 a move). The layout is saved as it is let go. The longest
  has no step of its own that costs: the root's 4, the workspace's 1.5 and the text's 7 run one after
  another, and all of them take longer in it.

A phone's window, on a small account of notes (`phone` in projects/be3/guides/performance.md). It runs on the
same VM, so it stands for how much work each thing is and not for a phone's speed.

| On a phone | Shown | step | frames | CPU |
| --- | --- | --- | --- | --- |
| Start | 1,220–1,295 / 1,119–1,138 | 70–113 / 61–72 | 68–83 / 66–68 | 2,597–2,626 / 2,042–2,090 |
| Scroll the list | 24 / 20 | 5.2–5.9 / 3.7–4.0 | 67 / 67 | 232–257 / 251–304 |
| Open a note | 385–463 / 150–167 | 51–73 / 15–17 | 37–48 / 22–23 | 859–1,027 / 372–456 |
| Open a long note | 141–174 / 116–139 | 13–16 / 14–17 | 26–28 / 22–24 | 354–406 / 290–324 |
| Fling a long note | 21–22 / 21–22 | 4.7–5.0 / 2.9–5.4 | 114–117 / 112–114 | 1,499–1,538 / 1,239–1,362 |
| The keyboard comes | 52 / 52 | 3.8–4.9 / 2.7–3.2 | 9 / 9 | 23–29 / 24–25 |
| Type a letter | 11 / 6.7–7.6 | 8.5–9.2 / 5.0–5.4 | 9–24 / 8–9 | 50–62 / 39–43 |
| Type a page, a word at a time: settled | 8,514–8,722 | 31–41 | 4,997–5,104 | 10,029–10,425 |
| Back to the list | 70–71 / 70–87 | 3.8–3.9 / 3.0–3.9 | 20 / 20–21 | 89–107 / 97–139 |
| Search for a note | 35–52 | 21–22 | 13–16 | 73–75 |
| Bring the app back | 35 | 0.5–1.3 | 5 | 3.5–5.1 |
| Open a note offline | 235–293 / 106–123 | 14–16 / 9.0–14 | 27–31 / 22–26 | 425–443 / 180–215 |
| Type a letter offline | 4.9–5.8 / 5.5–6.2 | 3.4–4.1 / 3.7–3.9 | 11–18 / 8 | 34–38 / 39–42 |
| Come back online | 55–60 | 3.2–4.8 | 100–106 | 284–333 |

An opened page moves in the frame after the tap and slides for about 176, so what is shown above is its
content, which loads beside the slide. A slide's frame takes 3.4–4.3 (median), and the longest, as the tap is
answered or the content comes, 18–28; one of a note opened first, while its app starts, 7–9.

| A minute alone | Frames | Wakeups | CPU |
| --- | --- | --- | --- |
| In a note just typed in | 81–125 | 368–467 | 182–235 |
| Put away | 9 | 48–51 | 42–51 |
| Offline | 80–88 | 298–307 | 150–162 |

150 ms away, every one of these is as fast as 30 ms away, and offline too (by hand: a text opened and shown
again in 28, the New menu in 108).

Not measured yet: unlocking, dragging between apps and a chat message arriving.

A letter typed into a text costs the stack's instance about 3.3 ms of CPU, much the same from 1 KB to
1 MB (December 2026): stepping, waking and routing its tasks 0.98, encoding 0.40, the type modules'
host side 0.39, V8 running or compiling unoptimised code 0.34, serving editors 0.22, handing over what
the page sees 0.17, counting what the instance is watched for 0.15, the worker's own passes 0.13,
socket 0.11, disk 0.09, graph 0.08, sealing 0.08, metadata 0.05, search 0.01. It is spread flat, with
no part worth a step of its own; projects/be3/decisions/the_stack_steps_and_passes_as_its_type_modules_do.md
has two tries at fewer steps that saved nothing.

## Steps

In the order a person notices them. Each lands with a test that holds it by a count (rows built, nodes
laid out, commits written, steps taken), never by time.

### 1. Starting again shows what this device holds at once

Started again with a large canvas open, the app shows its folder and the canvas after 2.9–3.1 s, while the
store indexes what was imported for another 16 s.

- Find what the first screen waits for, and show it from what this device holds.
- A new session writes its dock's layout twice as it starts, empty and then with the files: once
  costs a round less.
- Hold: the calls answered before the first listing is, which do not grow with what waits.

### 2. Opening anything is under 100 ms again

Opening a small block again takes 125–226 ms, of which its app's longest step is 11–21 ms; the rest is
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

On a phone, a tap on a text in the files takes twelve rounds of the apps' frames, and a frame has eight
(`FRAME_ROUNDS` in be-sdk-root), so the text shows in one frame, and its own dock (its tool bar) and the
caret in the next. What each round waits for:

1. The files hear the tap and ask for the block to be opened.
2. The workspace, whose tab for it the root's dock now shows over the files, hears where its bodies go.
3. It places the block in the tab's body, and the text's app opens the editor.
4. The text lays out its first view.
5. The workspace hears that the keyboard is in the tab's view.
6. It passes it on to the text, which asks for the layout its dock had last.
7. The workspace restores that for the text's dock (`child-request`).
8. The workspace and the text hear where the root's dock put what that changed.
9. The next frame, which asks every app: the workspace has heard of the dock the text declares.
10. It joins that dock to its own.
11. It hears where the root's dock put it, and places the text in its bodies.
12. The keyboard goes on into the text's own tab.

One round more among the first eight puts the text's first picture itself at the edge of its frame. The seventh goes once a dock's
layout tree comes with what it kept (a_shared_layout_tree.md); the fifth and sixth go if the view placed
in a tab the keyboard is in gets it at once.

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

### 5. An upload does not hold the stack

An import goes a few milliseconds a step and is kept in one commit, a step of its own: 0.26–0.29 s of CPU
for 3,000 notes, most of it making the rows, which could be made some at a time before memory has any.
On a device it also has some 6,000 files synced, each by a call: a guest's sync of the store's directory
does nothing (`fd_sync`, projects/be3/crates/be-wasm-host/src/wasi.rs), where one `syncfs` could take them all.

- The store's one thread serves every app, so all its long work gives it back every few milliseconds, as
  looking blocks up in the search index does (`Pace`, projects/be3/crates/be-host-stack/src/pace.rs):
  sealing and sending what waits (a commit for each block), reading a large block for the search index and
  merging the index's segments. Find any other by its longest step.
- A device new to a workspace of 3,000 notes: the step as the workspace opens takes 120 ms, and the first
  drawing of the files list is the window's longest frame, some 300 ms.
- Closing waits for the step the store is in, so how long it takes varies with what that is.
- The server tells a device of its own creations (`Event::Roots`), so each block made at the top
  lists the whole top level again: leave out the connection that made the change.
- Hold: the most blocks one step takes.

### 6. A long upload is not an error

The server takes 1,200 log entries a minute from an account, so a chat imported with 10,000 messages
uploads for over eight minutes, and says meanwhile that a change "could not be sent yet". An
importing device sends its entries in one call that counts once, or the sender waits without calling
it a problem.

### 7. The first gestures in a large text

Undo, Ctrl+End, select all and a paste take 21–46 ms the first time in 1 MB, and select all 23 ms every time.

- Hold: lines measured for each.
- Not taken: the tree of the Markdown lines around the caret kept from letter to letter saves 0.2 ms of 4.5,
  but tree-sitter-md's incremental parse may differ from a fresh one, so colours would depend on past edits.
- Not taken: the copy of the text a letter makes for the views' snapshot is 0.1 ms in 1 MB, and going without
  it takes two buffers that take turns.
- Not taken: a changed node whose size stays the same laying out alone, instead of with what is above it up to
  the nearest boundary. What is above costs 0.05 ms of a letter's 3, and it takes every answer a parent reads
  of a child, not only its size, to be kept and compared.
- Not taken: the bounds a hit test goes by kept from layout to layout. Making them anew is 0.05 ms of a letter.

### 8. A moving sheet costs a frame almost nothing

Measured by `host-bench sheets`' gestures on the Linux VM, CPU a frame, all processes' threads together:

| | Median | Of it the root |
|---|---|---|
| the host menu follows a finger | 1.7 ms | 1.4 |
| the files' New menu follows a finger | 2.6 ms | 0.95, its app 1.3 |
| the frame that opens the host menu | 18 ms | 12 |
| the frame that opens the New menu | 11 ms | 3, its app 9 |

A moving sheet settles nothing and lays out two nodes. What is left of a frame is the drawing of the
whole surface the sheet is in: some 35 % of the root's thread for its own menu, with the compositing
after it, and most of what an app does for one of its own.

- A sheet is a surface of its own that a transform moves, for the root's sheets and the apps' alike, so a
  moving sheet paints nothing. An app's scrim is a layer of its own already (`frame-report.scrim`); the
  root's sheets still paint theirs, and say it the same way.
- The frame that opens a sheet misses the display's next one. Its cost is spread flat: a third is building
  the menu, a fifth laying it out and drawing it, an eighth settling the session, a tenth telling the dock and
  its apps where the keyboard went, and no function takes 3 %. Nearly two thirds of it runs in code V8 has not
  optimized, as each part runs only a few times. The first opening after a start takes some 8 ms more, as it is
  the first call of functions V8 has yet to compile. What makes a row of fewer parts makes every menu and list
  open sooner.

The goal is 1 ms of CPU a frame, 4 at the longest. Hold: while a sheet moves, what is painted, laid out
and asked for in a frame, each counted, doesn't grow with the page beneath or with what is on the panel.
