# Performance

Measuring and profiling beui's and be-host's performance, and keeping what `./scripts/verify`
costs the build server down (Keeping verify cheap). Ideas already tried and set aside are
in `projects/be3/decisions/` ("Ideas set aside", below).

## Benchmarks

`//projects/be3/crates/be-tool-bench:suite` is every benchmark in one directory, built in release whatever
the command asks, with be-host and the apps the end-to-end ones open (`bench_apps` in
projects/be3/crates/be-host/BUCK; `-c be3.apps=text` builds only the text editor, which is all
`app-notes-on-a-phone` opens), and `list` needs only the program that runs them:

    ./scripts/buck run //projects/be3/crates/be-tool-bench:bin -- list
    ./scripts/buck run //projects/be3/crates/be-tool-bench:suite -- run [--rounds=N] [NAME...]
    ./scripts/buck run //projects/be3/crates/be-tool-bench:suite -- compare BASE [--rounds=N] [NAME...]

`run` prints each metric's fastest, median and slowest over N rounds (3). `BENCHMARKS` in
projects/be3/crates/be-tool-bench/src/suite.rs lists them and says how to add one.

### be-host end to end

`//projects/be3/crates/be-host-bench:bin` (the suite's `app-canvas-and-text`) times what a person waits for:
signing in through the portal, making a folder, a canvas and a text block, drawing a rectangle
and a pen line of 10,000 samples (`HOST_BENCH_POINTS`), pasting 50 MB of text
(`HOST_BENCH_TEXT_BYTES`), saving, closing and exporting; then a second device recovers the
account, reopens both blocks and exports again. It fails unless both exports are identical and
each block paints the same on both devices; the text is painted from its start, since where a
device left it scrolled is that device's own view state. It takes about three minutes; lower the two sizes
while working on it.

- It drives be-host headless through `be_tool_drive::Driven` with `BEUI_RENDERER=none`, so it
  measures the host's work and not a software GPU, against a be-server in its own process 15 ms
  away each way (`BE_LATENCY=30`), the server pinned to one core. Every wait is one the host
  answers (`drive wait`, `settle`), never a poll, and every command passes `--changes=0`.
- A headless host with a renderer composes its window only when it is asked for a shot. To time
  what composing costs (glass, a window dragged over others), ask for a shot of every frame.
- "Save" is how long `hurry on` takes to settle after an edit shows: the seal a person's edit
  would wait 750 ms for, published to the server.
- The pen stroke (`drive pen draw`) sends its first and last 400 samples at 4 a frame, as a
  stylus does, and the rest at 1,000 a frame, so `canvas.line-draw` measures the work the samples
  cause rather than 10,000 frames. Each slow stretch reports its longest host frame and canvas
  app step (`drive frames`, the step in CPU time) and how long the ink takes to catch up with the pen (`-catch-up`). A
  host frame waits for apps only until its deadline (projects/be3/guides/apps/runtime.md, Settling), so the canvas's share shows on the app's
  line. The export must hold exactly the samples the canvas keeps (667 of 10,001,
  `canvas.line-points`).
- It does not measure GPU drawing, frame pacing, TLS setup, bandwidth, a large organization, a
  warm relaunch, or two devices editing at once.

The suite's `app-gestures` (`host-bench gestures [LATENCY]`, milliseconds there
and back, 30 unless given) does what a person does in a small and a large
block of each kind, and around them: opening, typing, scrolling, dragging, undo, menus, resizing,
starting again. It imports one file of them all (`documents.rs`; `host-bench documents FILE ITEMS`
writes it, to import by hand) and does each gesture twice, so
`first` is with cold code and `again` with warm. For each it reports when what shows first changed
(`answered`, and after how many frames), when what was asked for was on screen (`shown`), when the
host settled, and the longest step of any app (`longest-app-step`, in CPU time). `drive frames`
gives the same for a gesture made by hand: ask it once before, as it starts counting anew.
It also reports what the gesture cost until a second after it settled, so that a list still
gliding and an edit being kept count: the frames the window drew (`frames`), the longest of them
(`longest-frame`) and the CPU time of
every thread of be-host (`cpu`), its answering drive included. With no display the window is drawn
at 60 Hz at most (be-lib-window-dummy), so an answer that takes a second frame takes up to 17 ms more, as it does
on a screen.

`left_alone` (`measured.rs`) reports a minute in which nobody does anything: how often the host's
threads woke (`alone.wakeups`, their voluntary context switches, by thread on stderr, of those still there at the end), the frames
and the CPU time. Judge a change to timers, retries or animations by it.

`app-notes-on-a-phone` (`host-bench phone`) reports the same at a phone's size and by
touch: starting, scrolling and opening notes, typing with the space the keyboard leaves, going
back, searching, put away and brought back, and with the server gone (`Server::reachable`). A
scenario is a file of its own beside `gestures.rs`, made of `Host::gesture`, `twice` and
`left_alone`, with its name in `main.rs` and an entry in the suite. It stands for the work a phone
does, not for its speed.

`app-desktop` (`host-bench desktop`) is the desktop a person lives in, on an ordinary display with a mouse
and at the PineNote's size on e-paper with a finger: its panels, sessions and their tabs, carried, split and
resized, windows switched, snapped and maximized, and a minute left alone with nothing open, with two sessions
and with programs beside one. The sessions run without drawing; the part with programs draws, as only a host
that draws is a compositor. Several displays are `app-drags`'. The code cache is written now and then
(be-wasm-host's `cache.rs`), some 60 ms of CPU that lands in whichever action it falls in: add up a panel's
actions before calling one slower.

The suite's `app-recorder` (`host-bench recorder`) does the same gestures, scrolls far and leaves
everything alone for a minute, by one host, with recording for bug reports off, on, on and off again
(`off-1` to `off-2`) after a pass that is not measured, and prints the performance report's
`recorder:` line: compare the two offs first, as they say how far two passes differ by themselves.
Then a host that draws and is filmed, as only a window that is seen has frames to record, drags a shape
in its canvas, the canvas out to a window and that window about: `drawn.*.recorded-a-frame` is how much
each frame wrote of what it was put together from.

The suite's `app-drags` (`host-bench drags`) drags a tab along its bar, into a split, home, to a window
and onto a further display, a window by its title bar and the splitter, with a mouse and a finger, 90
moves at 60 a second. For each it says the median and longest frame of a move, the frames and root passes
a move took, each app's steps during the moves and after the drop, the drop's longest frame and how long
until all is at rest (`drop.whole`, the spring's glide included), and be-host's CPU time.

The suite's `app-sheets` (`host-bench sheets`) opens the host menu and the files' New menu as sheets at a
phone's size, moves each by its grip as `app-drags` drags, and closes it. The first is drawn on a surface
of the root's own and the second by an app, so what is in the root's step of both is the root's.

The suite's `app-glass` (`host-bench glass`) slides a page back under a phone's bar, scrolls the list of the New menu's
sheet and moves the sheet itself, solid and then of glass, each step drawn by a software GPU. `drawn` is the time that took, the measure of what the
window composes; `HOST_BENCH_SHOT=PATH` writes what it shows beside `PATH`.

The suite's `app-starts` (`host-bench starts`) starts be-host again and again over what its
earlier runs left, the code cache with it, until the workspace shows with nothing open, and until a
canvas does that was open. Look at its CPU time as well as its wall time: V8's threads compile beside the
app, and on a phone they take the cores it draws with.

The suite's `app-on-a-new-device` (`host-bench fresh`) imports 3,000 notes on one device, then signs in
on another: until its files show, and what it takes the workspace in with. Look at `longest-app-step`,
`import` among them: whatever asks the block stack for something waits for the step it is in. It is CPU
time, so a step that waits for the disk is longer than it says.

The suite's `app-letters` (`host-bench letters`) types a sentence at ten letters a second in a note of
1 KB, of 100 KB and of 1 MB and in Rust of 1 KB and 1 MB, and says the CPU time and frames a letter costs, by the host's thread, the text app and be3.stack (without
drawing), then what a move of the splitter beside the text does (`drawn-in`), which lays it out at a new
width. What grows with the note is a cost by its length. A letter costs the window a frame for
each step of the root's, so `frames` says how often it was woken: to find by whom, trace what rings
its bell (`Bell::ring`, projects/be3/guides/apps/runtime.md) and the calls each step started.

The suite's `app-board` (`host-bench board [LATENCY]`) does what a person does on one canvas that
only grows, of 100, 10,000 and 100,000 things (`documents::board`: shapes, strokes and texts, with
pictures, notes and chess games among them): opening it first and again, panning and zooming near
and far, drawing, adding, moving everything, undoing, a move in a game, leaving it alone for a
minute, closing. Besides what `app-gestures` reports it says what be-host and each app hold.
`HOST_BENCH_THINGS=N` does one board of N things, and `HOST_BENCH_STEPS=1` prints each app's steps and
the CPU time of each of be-host's threads for each gesture, in every scenario.

The suite's `app-embeds` (`host-bench embeds`) opens a canvas of 50 texts, then databases, then
canvases, each large in view, on a desktop's dense display and on a phone's, zooms it out and in
again and says what each zoom costs once it rested, and what be-host holds. It draws, on a
software GPU, as an embed is a picture: read its CPU time, which leaves that drawing out, and not how long it took.
`HOST_BENCH_SHOT=PATH` keeps a shot of each.

### beui

- `//projects/be3/crates/beui-demo:example-open-bench -- [PAGE]` opens each demo page from its catalog row,
  once cold and `REPEAT` (10) times warm in a new document each, and prints cold, warm fastest,
  median and slowest, allocations per open and geometric means. `VERBOSE=1` splits each open
  into interaction, layout, paint and accessibility; `UNPLACED=1` lists what an open built but
  never laid out, by component, which is what to build lazily; `GPU=1` adds the renderer's
  `prepare`, which without a GPU mostly measures lavapipe. The target is under 2 ms warm. Each
  open builds a new document, so per-node tables grow from empty every time; a long-lived
  document reuses slots, so that growth in a profile is not a real cost.
- `//projects/be3/crates/beui-demo:example-space-bench -- [cursor|resize]` (the suite's `space`) runs the demo
  in the VR simulator on an offscreen GPU: `resize` drags panel corners, `cursor` switches
  between two cursor icons every frame. It prints the median and slowest `Runner::frame` and
  `present`, beui's layout and paint, and how many windows' outputs changed. On lavapipe judge
  `frame`, not `present`; `NO_GPU=1` measures only the program's work. In October 2026 a resize
  step's frame was 7 to 9 ms and a cursor switch's about 4 ms.
- `//projects/be3/crates/beui-host:example-text-bench -- [NAME]` times resizing and editing text.
- `//projects/be3/crates/beui-renderer-wgpu:example-render-bench` (the suite's `renderer`) draws fixed scenes
  through beui-renderer-wgpu into a 1920 by 1080 offscreen target: a page of text, 10,000 canvas
  shapes panned and zoomed, a blur at radii from 0.5 to 64, opacity groups eight deep, and a
  64-point damaged square in a full window. Each scene is painted before the clock starts, so it
  reports the renderer's CPU time to prepare, encode and submit a frame and, where the adapter
  has `TIMESTAMP_QUERY`, the GPU time between two timestamps around the encoder `render`
  records into. That leaves out the uploads and submissions `prepare` makes itself, and on
  Metal the timestamps of the empty passes that bracket it may read about 0. It prints the adapter and
  reports nothing on a software one (`DeviceType::Cpu`, llvmpipe), which is every agent VM's:
  there it only draws a few frames of each scene, so an agent can check it runs, and people
  compare it on machines with GPUs. A benchmark that reports nothing on purpose calls
  `be_tool_bench::refuse`.
- The open and space benches run the real `Runner` with no drive layer (so no accessibility
  dump) and a stopped clock, pushing inputs as a platform would.

### Apps and the server

- `//projects/be3/crates/be-wasm-host:example-gpu-calls` times each of an app's per-draw wasi:webgpu calls
  (be-wasm-guest-webgpu's) through V8 into wgpu's noop device: about 50 to 65 ns a call in
  release, and 100 for `set-bind-group`, whose error could hold a string. Each call looks
  up its pass, which keeps its device, and records into it in place (`Gpu::recorded`); moving
  a pass out of its table and back each call, with a lock and an owner lookup, cost about 125.
- `//projects/be3/crates/be-block-model:example-document-bench` (the suite's `document`) times encoding,
  decoding, editing a copy of, undoing in and merging realistic documents (a checklist, canvases, a
  database, texts, a drawing), and prints their sizes, how they split into parts and what a save after
  a small edit rewrites: run it when changing the part sizes in parts.rs or what an object holds. A
  document's copies share the fields neither changed (`Fields`), so a copy costs its map of objects.
- `//projects/be3/crates/be-block-model:example-text-snapshot-bench` (the suite's `text-snapshot`) times an
  editor decoding a 1 MB text's snapshot and adopting its session state. The target is under
  1 ms in release.
- `//projects/be3/crates/be-block-graph:example-access-bench` times the server's access queries on an
  organization of 100,000 blocks.
- A head moved from elsewhere costs the holder a three-way merge over the whole content, a
  fast-forward too, so the reload keeps the identities edits on their way name
  (projects/be3/guides/type_modules.md, "Sealing"); only a holder alone, with no editor and nothing on its
  way, loads the head as it is.
- An editor's `examples/` are built for the host too (`app()` in projects/be3/buck/wasm/defs.bzl), which is
  how an editor gets a benchmark.

### Tables

`//projects/be3/crates/be-app-database:example-sheet-bench` (the suite's `sheet`) opens a table of 5,000 rows and
six fields through be-sdk-test and prints the wall time of a frame that scrolls, steps the selection a row down,
takes a letter into a cell and goes on to the cell below.

### The canvas

`//projects/be3/crates/be-app-infinite-canvas:example-canvas-bench -- [open|pan|zoom|drag|frame|frames|notes|cards|ink|long] [COUNT]`
opens the canvas through be-sdk-test on 100 and 10,000 shapes and prints each frame's wall time
(the whole host round trip, including the test host applying each edit), beui's phases, and the
most nodes a frame measured, placed, painted and described. For ink it counts frames from a pen
event to the first frame whose damage covers the pen. `shape()` is the one place the bench names
the canvas model. Measured in October 2026 (p50 wall):

| | 100 shapes | 10,000 shapes |
|---|---|---|
| open | 22 ms | 2.0 s |
| pan at scale 1 | 0.06 ms | 0.17 ms |
| pan at scale 0.1 | 0.10 ms | 4.1 ms |
| zoom | 0.11 ms | 1.5 ms |
| drag | 0.17 ms | 0.54 ms |
| pen move | 0.21 ms | 0.42 ms |
| pen lift | 0.13 ms | 0.24 ms |
| long stroke, first and last 200 samples | 0.37, 0.53 ms | 5 to 7 ms each |
| frames from pen event to ink | 0 | 0 |

What keeps a gesture's cost independent of the document's size:

- Every frame of a gesture writes the document (projects/be3/guides/adding_an_app.md, Gestures), but nothing walks it:
  a be-block-model `Document` updates its block references from what each edit touched; the
  host's worker encodes a snapshot only every few hundred operations; and pending edits rebase
  under a peer's numbered before them by what either touched (`Document::rebase`), with editors
  told by a `Beneath` operation rather than a snapshot (projects/be3/guides/blocks/apps.md).
- A frame's contents are drawn beneath one node (projects/be3/guides/canvas.md, "The model"), so
  dragging a frame with 1,000 shapes in it takes 3 ms a step, and 2 ms with them beside it.
- A pan, zoom or pen move places and paints only what is in view, found through a grid of world
  cells. A pen lift reads only the new stroke: the editor's catalog of frames, embedded blocks
  and bounds is fed by the entities each change touched, and only changed items are refiled in
  the grid (which the eraser also tests against).
- Accessibility follows the camera: each space a node lays children into is one accessibility
  node whose transform is the space's, so a pan or scroll changes that one transform.
- Accessibility looks only at the nodes something marked, and at what holds them, for why they were
  marked (`accessibility::Mark`): one that moved has its place told, one whose list changed puts the
  list together again from what is kept of those in it, and only one whose own content changed is
  described again. What changes what a node says of itself (its text, label, test ids or focus)
  marks it with `Arena::describe_again`; a colour does so only as it becomes clear or no longer is.
- A pen move costs the same at the end of a long stroke as at its start: the pen appends only new
  points (`InfiniteCanvasOperation::Extend`), the projection rereads only what was appended
  (`Model::reread`), and `freehand::LiveStroke` recomputes only the stroke's end, painting the
  settled part as kept pieces joined on seams (`PathPaint::with_seams`), which the renderer
  fills as one path so the seams do not show.
- Only the shapes near the view have signals and nodes (`Entities::shown`): those in the view and
  half its size around it. All of them do where there are no more than 2,000, and at full size and
  closer; of more, zoomed out, the largest do, and none under 8 to 6 pixels on screen. The others
  are drawn by their stand-ins (`root/stand_in.rs`), a run of them that follow one another in one
  drawing, kept through a pan or zoom. A block under 24 pixels is its card alone, unless its app
  shows it already and there are no more than 32 of them, and takes no press. What a person draws,
  holds or edits is built in the same frame; of what a pan or a zoom brings, 30 at most are built or
  let go of in a frame, the view's own first, their stand-ins drawn until then, so that zooming out
  over the whole canvas holds up no frame. Without motion, as on e-paper, they are built in one
  frame once the view rests. Hit tests, bindings, the selection box and the lasso read the rest from
  the content, through the grid (`opening_and_selecting_build_nothing_for_what_is_out_of_view`,
  `what_is_tiny_or_more_than_can_be_built_is_drawn_without_nodes`).

## Comparing two builds

Time on a shared VM drifts by 10% or more between runs, which hides most single changes. Build
both suites first, then alternate them:

    ./scripts/buck build //projects/be3/crates/be-tool-bench:suite --out DIR/base      # on the base
    ./scripts/buck build //projects/be3/crates/be-tool-bench:suite --out DIR/change    # on the change
    DIR/change/bench compare DIR/base [--rounds=N] [NAME...]

`compare` swaps which suite goes first every round and prints how much the change's fastest
differs. A suite copies everything it runs, so a later checkout does not change it.

What no suite measures (a profile's split of a frame, a scenario driven by hand) is compared the
same way and no other: keep both builds' hosts and staged apps, alternate runs of them, and compare
only runs of one alternation, half its pairs starting with one build and half with the other: the
second of a pair often runs warmer. The machine's speed can swing by half within an hour, so a
figure from an earlier session is no baseline. `perf stat` counts no instructions on these VMs.
host-bench runs without a renderer (`BEUI_RENDERER=none`), so its times are without drawing: say so
beside them.

- A page's fastest warm open is the steadiest figure; one run's median moves with the drift.
- Allocation counts don't drift (the same build gives the same count within one or two), so a
  change meant to allocate less shows there even when its time is lost in noise. Fewer
  allocations can still be slower (projects/be3/decisions/reactive_scopes_keep_their_simple_paths.md).

## Profiling

Release builds keep frame pointers, so perf walks stacks cheaply and completely:

    apt-get install -y linux-tools-generic
    echo -1 > /proc/sys/kernel/perf_event_paranoid
    cargo install rustfilt

The `perf` on the path refuses a kernel it has no package for; run
`/usr/lib/linux-tools-*/perf` instead. VMs have no hardware counters, so it samples the CPU
clock:

    perf record -F 10000 -g -o perf.data DIR/change [PAGE]
    perf report -i perf.data --no-inline --children --sort symbol --stdio -g none \
        -p 'Bench7release' -x --percent-limit 1 | rustfilt
    perf script -i perf.data --no-inline -F ip,sym | rustfilt

`-p` matches the mangled name of the function the measured work runs under, kept out of line
for this (`release` in the open bench, `lift` for the canvas bench's pen lift).

- Always pass `--no-inline`: without it perf runs addr2line on every frame, and a few seconds of
  samples take over fifteen minutes to resolve.
- Don't use `--call-graph dwarf`: it drops samples and cuts off beui's deep reactive stacks,
  skewing the profile towards shallow work.
- Allocation sites: `perf probe -x /lib/x86_64-linux-gnu/libc.so.6 malloc`, record with
  `-e probe_libc:malloc -g`, then `perf probe -d 'probe_libc:*'`.

### Profiling be-host

- `BE3_PERF_MAP=1 ./scripts/buck run -m release //projects/be3/crates/be-host:dev` makes V8 write
  `/tmp/perf-PID.map` (`--perf-basic-prof`), naming the apps' compiled wasm; record with `perf record -g -p PID` around
  the `drive` commands being measured.
- Each app runs on a thread named `app <id>` (cut to 15 characters), so `perf report --sort comm`
  splits by app and `--comms 'app be3.data'` keeps one. The block store is `be-host-be`, and
  `:dev`'s server runs on `tokio-rt-worker`. Without a GPU, llvmpipe's threads take most of a
  scroll's samples; leave them out.
- To see where a move's or a letter's time goes, record the scheduler (`perf record -a -e
  sched:sched_switch,sched:sched_wakeup`) beside the times each input came and each frame began and
  ended. Count from the refresh a frame was drawn for, not from the input: an input waits up to a
  whole refresh for its frame, which is no work, and hides what is.
- Time waits as well as work: an action that uses little CPU but takes long is waiting on round
  trips to the server. Run `drive hurry off` first, or sealing happens at once and anything shown
  only after a seal looks faster than in a window.
- To fill an organization with data, make a company organization on the dev host, add an agent
  (host menu, Agents), share a workspace with it, and point a `be` built from the checkout at it
  (projects/be3/guides/tracker.md): `be new-database`, `add-column` and `import` of a generated CSV make a
  tracker of any size.

## The performance report

For a device nothing can be attached to. "Copy performance report" at the top of the Performance
panel (the host's menu, Performance) copies how be-host's last frames went as text to paste into a
chat, and `drive performance` prints the same. be-host always keeps the last 7,200 frames drawn by a
running clock (a minute at 120 Hz), so have the person do what stutters, then copy. It names the
device, the build and the apps, never what the person works on: keep it so when adding to it.

- Its head: the build's tree hash, the device, refresh rate, each core's clock, the thermal status
  (Android), the nice values of the threads a frame waits on and whether a performance hint session
  names them (Android, projects/be3/guides/beui/platforms.md) and, for each guest, how many of its modules came from V8's code cache and how much
  optimised code is kept of them. The GPU, its driver, the pipelines this start had it make and in
  how long and, on Android, the bytes of them an earlier start kept, how long reading those took
  and the bytes there are now: a first start after an install, which found none, against the
  second says whether keeping them helps.
- A line for each second that drew frames, the median and longest of each part of a frame, then the
  20 worst frames with every part, the core each step's thread ended on, and each app's steps in
  wall and CPU time with the pixels they painted. A wall time far over its CPU time is a thread the system gave no core to; a
  long CPU time on a low core is a slow core; a long `present` waits on the display or the GPU.
- What passes between a refresh and its frame's start comes in three (`Refreshed`, Android only): `told`, until Android
  told the app, long where its main thread was busy (its touches come first) or resting; `heard`, until the
  frame's thread took that in, long where the frame before still ran or the system was slow to wake
  it; `begun`, from there to the start, the host's own.
- `miss` counts the refreshes missed before a frame, and after a `+` the frames that a picture owed
  by an app that shows something did not come for (`FrameDone::went_without`): what that app moves stands
  still for a refresh then, which a person sees as a stutter though no refresh was missed. An app
  whose pictures come steadily, each one refresh late, isn't counted (projects/be3/guides/apps/runtime.md,
  An app whose pictures don't fit), nor is one that starts, or has yet to show a picture.
- The block stack's writes and syncs of its files are those the host does for it (`fd_write`,
  `fd_pwrite`, `fd_sync`); what a commit costs beside them is in the stack's own steps.

The parts are recorded where they were measured already, on the frame's thread, with no lock and no
allocation: the runner's times (`Program::framed`, told once the picture is handed over, so what is
done with them holds up no frame), the root's passes and wait, and the apps' steps
as `drive frames` counts them (crates/be-host/src/report.rs).

## Starting be-host

Reopening the host goes straight to the workspace the last session left, with every step that
can overlap running at once (projects/be3/decisions/host_startup_overlaps_app_loading.md):

- Which organization an account opened last is kept with it, and the organizations it last listed
  in the refs database (`WorkspaceCache`), so a restart opens it without waiting for the server's
  list (`StackState::resume_organization` in be-host-core), or waits for that if it is gone.
- V8 compiles each module as it
  loads (Liftoff, a function as it is first called, then TurboFan on hot code). What TurboFan made
  is kept on the device (`be_wasm_host::cache_code_in`) and spares the next start its compiles. A
  library is compiled once per process and shared by every app that links it. Tests run on
  Liftoff alone (`BE3_V8_FLAGS=--liftoff-only`, `TEST_V8_FLAGS` in projects/be3/buck/wasm/defs.bzl): a host test lives a few
  seconds, and TurboFan's background compiles were a fifth of its CPU.
- On Android the pipelines the GPU's driver compiled are kept too, through updates (be-wasm-host's
  `kept_pipelines.rs`), since drivers there leave it to the app; desktop drivers keep their own.
  Each time it looks at them it logs how many pipelines were made, in how long and from how large a
  cache (logcat, `RustStdoutStderr`). The driver is handed them moved aside, and they are back once
  pipelines were made, so one that crashes on them does so once. Lavapipe answers with an empty
  one, so whether a driver takes pipelines back shows only on a device.
- be-host starts the root before it opens its window and steps it once (`RootShell::start_before_window`,
  `Root::prepare`, which the in-process test host takes too): the root's `begin` spawns the
  block stack's instance and the apps in use when the host last ran
  (`be_sdk_root::warm_app`), which load and link on their own threads while the window and its
  device are set up. They draw on a `be_wasm_host::Display` the window's setup connects
  (`window::connect`); one that reaches the gpu sooner waits for it on its own thread. The root
  reports the apps in use in `frame-done.apps-in-use`, be-host keeps them in its state
  (`warm_apps`) and hands them back at the next start (`host.warm-apps`). What an app sends the
  stack before the root reaches it waits until it does (`Embedded::forward`).
- The session comes to the window whole (be-root's `guest/arrival.rs`): until its main view and what
  it shows there, or in the root's dock, are drawn with what they waited for, `frame-done.shows` is
  `Nothing` and the window stays unseen, and after a second it is `Loading` and the root shows one
  bar, with its menu beside it from five seconds on (`Stuck`). It shows the bar only while named
  work is under way (projects/be3/guides/apps/runtime.md, When no session opens). Two seconds after its main view first drew it shows what there is. What a view still waits
  for is its `Loads` (`presented-frame.loading`), so what fills in later from the network must
  hold none.
- The page fetches and compiles its root, the libraries that is linked to and the block stack's
  module while it does the host's own (`prepare` in `web/app.js`, called by host.js), and hands them
  on as they are asked for (`be_wasm_guest_host::web::ahead`).
- On the page the root starts those apps too, once it linked. Chromium keeps the compiled code of a
  module fetched from the bundle only if it compiled as it streamed (`WebAssembly.compileStreaming`),
  so the host, the root, the libraries and every app are compiled so. The service worker (`web/sw.js`)
  hands the page each file as it arrives and keeps it meanwhile, under its hash.
- An app with no editors open idles in the root's pool, wanting no frames, and stops after
  `IDLE_TIMEOUT` (30 s, `be_sdk_root::stop_idle_apps`); an editor of it opened meanwhile finds it
  running. Apps it idles count as in use until they stop. While the system is short of memory
  they stop at once: be-host's memory sampler (projects/be3/crates/be-host/src/memory.rs) reads
  `/proc/meminfo` every 10 s, watched or not, and calls it short below a tenth available; the
  root hears it as `host.memory-pressure`. Only Linux reads it yet. Host tests take it to be
  never short unless they press it (`HostTest::press_memory`).
- The content of an editor's references (up to four) is prefetched once its block's node is
  known. The be worker joins queued `Open`s concurrently, but awaits listings between commands,
  so a query making several listing requests holds up everything behind it: a block's
  references come in one `ListReferences`.
- The root learns of every app from one file, `apps.json`, which it reads before it spawns any. workspace-ui keeps
  tab titles in the view state, so a restored tab is named before its block loads.

## Memory

On Linux under `--desktop`, be-host samples its own memory every 10 s (`projects/be3/crates/be-host/src/memory.rs`)
and keeps a point a minute, the peak of each measurement through it, for 48 hours. The
Performance host panel draws them above its timings; `$XDG_STATE_HOME/be-host/memory.tsv` (beside
the login session's log, and kept as `memory.previous.tsv` by the next run) has the same minutes
as lines of KiB, each wasm guest's memory too, for plotting elsewhere.

- Resident is `RssAnon + RssFile + RssShmem` from `/proc/self/status`. Shared is mostly the `wl_shm`
  buffers of Wayland programs' windows, which their own processes count too.
- An app's wasm memory never shrinks, so it is that app's peak heap
  (`be_wasm_host::memories`, kept by be-wasm-host after each call into the guest).
- What an app holds is mostly its tree: the memos, effects and nodes of its components, not its
  documents. In a native release build a shape of a canvas, a component of its own, holds about 30 KB,
  a button of a bar 50 KB and a text area 340 KB; in wasm, about half. So what there are hundreds of is
  painted, and has a component for what is worked with alone.
- `malloc heap, free` is what glibc holds and has not given back (`mallinfo2`). If it grows
  while nothing leaks, the allocator is fragmenting, not leaking. The code cache's thread hands
  it back after each write (`give_back_freed_memory` in be-wasm-host's `cache.rs`), as compiling
  frees buffers of tens of megabytes on V8's threads: about 370 MB after a cold start.
- A leak shows as a line that keeps rising while the computer is idle, or that steps up at each
  screen lock or terminal switch and never comes back down.

The guests' wasm memories are small next to be-host's own: what dominates is V8's hold on each
compiled module, its bytes and what it decoded of them (about the module's size again), and the
code Liftoff compiled. be-wasm-host keeps of an app library only its shape (`Host::source`), and
reads its bytes again to trim it for a set of exports no load needed yet; `keep_compiled` finds a
module again by the bytes V8 holds for it, not a copy. In December 2026 be-sim-host's
`be_root_run_without_a_ui_answers_the_platforms_push_asks_through_its_instance` went from 747 MB
resident to 484 MB with those two. heaptrack (`apt install heaptrack`) on a test's harness, run
from its `[command]`, names what holds the rest (`heaptrack_print -l 1`: what is still allocated
at the end).

A root guest's host zeroes every frame the root sent once it has read it
(be-wasm-root-host's `Core::received`), so a password handed over (`host.unlock`) lives on
nowhere in the host's copy: a memset over bytes it has just decoded, small next to the decode.

## Size

What ships is `./scripts/deploy`'s `//projects/be3/crates/be-host:native-release`, as `-m release` builds it:
be-host and the `.wasm` of every app, library and type module, which V8 compiles as they load. In
October 2026 on Linux x86_64 the `.wasm` came to 198 MB (mostly apps, each instantiating beui's
and `beui-reactive`'s generics for its own types; type modules about 1.8 MB each) and be-host to
102 MB (with fat LTO, since removed: projects/be3/decisions/no_lto.md), before linking V8 made it about 36 MB larger.

To see where it goes: `size -A` and `nm -S --size-sort -C` for be-host, twiggy (`twiggy top -n
100000 --format csv`) for a module. Attribute a generic
instance to the innermost first-party type in its name, not to `core` or `alloc`. Code in a
generic function that does not depend on its type parameter is copied for every instance and
every closure type, so moving it out (`probe_erased`, `Computation::new`'s `parts`) shrinks every
module. The release settings and the alternatives measured are in
projects/be3/decisions/shipped_bundle_size_settings.md.

## Keeping verify cheap

The build server (projects/monorepo/guides/build_server.md) runs every `./scripts/verify` of every agent and is
pinned at full CPU, so what an action costs is its CPU seconds, not its wall time: a test made
faster by more threads is no cheaper there, and one that waits idle costs little.

### Measuring

- **Tests.** Every test's launcher (projects/monorepo/crates/be-tool-run-test) ends its output with
  `run-test: the test used 12.3 s of CPU (10.1 user, 2.2 system) in 5.0 s, at most 812 MB
  resident`, counting every process the test started: it adopts what the test orphans (a
  browser's renderer and GPU processes, a server it stopped) and reaps it once the test ends.
  `./scripts/test` prints it; verify's record keeps it as each test's `cpu_seconds`, and the
  dashboard's "Costliest tests, by CPU" ranks tests by it. `target/verify-events.json-lines`
  holds it for every test that ran (each test action's `stderr`), not for a cached one.
- **Other actions.** buck2's event log keeps only wall time, and a cached action's
  `execution_time_us` is the wall time of the run that filled the cache, under that run's load.
  For CPU, run the action here: `./scripts/buck aquery 'all_actions("//projects/be3/crates/x:test[run]")'
  --output-attribute cmd` gives its command, `./scripts/buck build -M all` of its inputs fetches them,
  and the difference in the busy columns of `/proc/stat` around a run counts everything it
  started. bash's `time` misses a browser's processes, which are reparented and never reaped.
- **Per test in a crate:** run its `:test-harness` here with `RUSTC_BOOTSTRAP=1 HARNESS -Z
  unstable-options --report-time`.
- **A cached test** keeps its output, `run-test` line included, so `./scripts/test //projects/be3/crates/x:test`
  reads what each of a crate's test targets cost without running them again.
- **A whole verify.** `target/verify-events.json-lines` is buck2's event log of the last verify's
  main run (its fix round's and again round's are `verify-fix-events.json-lines` and
  `verify-again-events.json-lines`, projects/monorepo/guides/buck2.md, What verify builds; each round sends a record
  of its own, and `target/build-record.json` is the last one's):
  each `SpanEnd` with `ActionExecution` data names the action (its `key`'s owner and
  configuration, its `name`'s category), whether it was cached, and `execution_time_us`; summed
  by category and configuration, that says where the work went. `target/build-record.json`
  holds the critical path, each step with its queue time: when queue time is most of it, the
  worker's slots were full and the wall time follows the total work. A verify's wall time is its
  rounds': the fix round's, about the cache and analysis when nothing needs fixing, the main
  run's, and the again round's only when the main run accepted a painting.
- **One rustc action.** A compile's CPU is not in the log, and `aquery` prints placeholder paths
  for a rustc action. To run one here:
  1. Append `compile_error!("measure");` to the crate's root source.
  2. Build the target with `--materialize-failed-inputs`, so the failed action's inputs are in
     `buck-out`.
  3. Take its digest from the build's output (`Remote action digest`) or from `./scripts/buck
     log what-ran --format json`.
  4. Read the Action, then its Command, from the CAS at `cas_address` in
     target/build-server.buckconfig (the relay on 127.0.0.1 behind an HTTPS proxy), with the
     Remote Execution API's `BatchReadBlobs` (Python's grpcio and the protos are enough): its
     arguments and environment.
  5. Restore the source and run the command from the repository's root with that environment,
     `BUCK_SCRATCH_PATH` an empty directory and the args file's paths absolute, around the
     `/proc/stat` count above. Change a flag in the args file to measure it.

### What it cost in November 2026

One verify that reran every test (a change to the launcher) spent 1,154 CPU seconds on 613
test actions. Changes to be-host or to any app rerun most of them, since the host tests and
web host tests depend on be-host and every app. In CPU seconds:

| | CPU s |
|---|---|
| 127 host tests (projects/be3/crates/be-host-tests), 0.8 to 7 each, median 2.5 | 355 |
| be-host's `:push-web-host-test` (two accounts, the whole web host in Chromium), now thorough | 287 |
| be-block-client, be-server, beui-host (in-process, many tests) | 51, 38, 43 |
| beui-tests' `:web-test` and beui-demo's `:web-html-test` | 35, 23 |
| the largest app tests: infinite-canvas, beui-demo, map, desktop | 32, 26, 22, 17 |
| 151 be-host-stack parts | 29 |

A change under beui recompiles each of about thirty app test modules. Each is linked against the
shared libraries (projects/be3/guides/app_libraries.md, Tests), so it holds only its crate and its tests:
checklist's is 3.3 MB, where with base, beui and be-sdk-test in it, as until November 2026, it
was 47 MB. Its rustc, about 13 CPU s here, is the compile of the crate itself; the link
was never the cost.

Since then the web host tests draw a smaller page (a quarter less) and are thorough tests, which
verify leaves out (projects/monorepo/guides/buck2.md, What verify builds); the C under host builds is optimised.

### What it cost in December 2026

A one-line public addition to be-wasm-schema (beneath 156 Linux and 151 `wasi_guest` crates)
took verify 14 min 40 s on an idle build server: 2,919 actions, 10,170 execution seconds. Of the
875 s critical path (the metadata chain from be-wasm-schema up through beui and the dock to
be-host's link, then the slowest host test), 600 s were queue time, so the wall time follows the
total work, about `execution seconds / 16`. By kind of work:

| Work | Execution s |
|---|---|
| rustc for `wasi_guest`: 32 app test modules 1,393; 64 `:wasm` (apps 487, type modules 341); 191 libraries 916 | 3,140 |
| Painting tests: 211 host tests 2,588 (median 11.7 CPU s); app tests 309 | 3,010 |
| rustc for Linux: 122 test harnesses 659, rlibs 468, metadata 256, check pass 127 | 1,550 |
| be-host's `:web-dist` | 680 |
| The host tests' code-cache genrules, 26 at 25 s | 656 |
| Other tests: be-block-client 132, be-host-stack's parts 290 | 630 |
| beui's HTML core (`wasi_html` 286, `linux_x86_64_html` 143) | 430 |

Since then app test modules and type modules compile at opt-level 0 on wasm (149 CPU s to 29
for be-app-database's test module, 38.6 to 7.3 for be-type-logic-grid's `:wasm`), the code
cache and its genrules are gone (they saved the tests nothing), tests run on Liftoff alone (a
host test 12.5 CPU s to about 9.8), and `:web-dist` and the HTML core are thorough. Pipelining's
`-Zno-codegen` metadata compiles were 670 s across every configuration, each repeating the
frontend of the rlib compile beside it.

Later in December the host tests ran in process, 238 of them in 48 shared groups, and the block
stack's instance became a guest every test starts, which cost about a fifth more per test. A
group's process then kept the modules it compiled across the hosts its tests start, as be-host's
shared sessions already did (`be_host::testing`, `keep_compiled`); a painting's tidy was
compiled optimised (a quarter of the CPU of a test painting a large window); a guest's `fd_sync`
honoured `BE3_NO_FSYNC`; and the 32 MiB drop became thorough. Run locally, the 48 groups went
from 1,738 CPU s to 1,114, and a be-host edit's verify spent 1,511 execution s on painting tests.
What is left of a test is spread thin: guest code under Liftoff, instantiating each guest,
V8's GC, and the stack's SQLite.

A `run_apart` part (projects/monorepo/guides/buck2.md, Tests) costs its test, not its process: in December 2026
be-host-stack's 290 parts spent 213 execution seconds, of which the launcher, the harness's start
(about 10 ms) and the worker's setup of each action (about 0.01 s, inputs hardlinked) were
almost nothing; 30 of its tests run one process each and all in one process cost the same CPU
here. The rest was 120 CPU s of the tests' own work (in debug: the stack's `seen` handover's
round trips, SQLite) and about 90 s of waiting, most of it in a few tests that waited
out a real-time limit: grouping parts into fewer processes would save nothing there.
`flushes_give_up_sooner` in be-host-stack's tests took 29 s of that waiting off seven of them.

### What a commit reruns

Over the 300 commits to November 15, 2026, 244 edit a crate's library, and such a commit reruns
about 486 CPU s of tests on average (each target's CPU from its cached output, times the share of
those commits that rebuild it), measured before projects/monorepo/buck/rust/third_party.bzl applied the
`[profile.dev.package]` overrides. Two thirds of that is the host tests: all 136 run be-host,
which 192 of the 244 commits rebuild (through beui, the dock, the block stack and the server, all
of which they exercise), and they cost about 416 CPU s a run, 6% less since. Next come beui-host
(42 s a run, rerun by 115 of the 244 commits), be-host-stack (26 s, 174), infinite-canvas (28 s,
148), be-block-client (58 s, 59), beui-demo and the desktop app. A host test costs at least about
0.9 CPU s on the build server (before the fix; about 11% less after it), the start and stop of
be-host with the base apps; most of that was then the apps' start in wasmtime (module
deserialization and type registration), which V8 has since replaced, not signing in or the
embedded server.

### Rules

- **Wait for a signal, never for time** (projects/be3/guides/testing_a_gui.md). A sleep costs no CPU but a
  timeout that fails costs a whole run again. A test waiting idle still holds one of the build
  server's slots, so a test that waits out a real-time limit on purpose shortens it: be-host-stack's
  tests flush, or stop the stack, with the server silent under `flushes_give_up_sooner`, since
  such a flush seals at once and then waits on an answer the server will not give.
- **Make only as much data as the test needs.** A test that crosses a batch or chunk boundary
  lowers the constant under `cfg(test)` rather than making hundreds of objects to cross the
  production one (`CONTENTS_BLOCKS` in be-block-client), and a quota test inserts rows rather
  than making them through the API.
- **Browser tests draw on the CPU.** Chromium runs WebGL on SwiftShader, which rasterizes every
  pixel of every canvas on as many threads as the machine has; the GPU process was half of a web
  host test's CPU. Keep pages small (the web host tests are 960×600, a quarter cheaper than
  1280×800) and steps few. An idle page costs almost nothing: beui draws only what changed.
- **Host tests paint, they do not draw.** A host test runs with no GPU renderer, so neither
  be-host, its root nor its apps draw through lavapipe (projects/be3/guides/testing_a_gui.md, 6); only a test
  that reads pixels or shows textures asks for one (`Options::gpu`). Under be-root that took
  a start-and-close test from 6.4 to 4.0 CPU s.
- **Each start is paid per test.** A web host test's server, Caddy, Chromium and sign-in cost
  about 30 CPU s. A host test's be-host start costs about 4 CPU s alone, and about 3 less
  as a session of a shared host after the first in its group (projects/be3/guides/testing_a_gui.md, Shared
  starts). Put a new check into an existing scenario when it needs the same setup.
- **Optimise what a test runs a lot, not the test.** Hot dependencies are compiled optimised in
  dev builds (`[profile.dev.package]` in Cargo.toml: the ciphers, Argon2). A generic function
  is compiled at the level of the crate that instantiates it, so list that crate too: with
  be-block-keys, which instantiates the seal's cipher, at 0, decrypting ran at 3 MB/s. The C a
  third-party build script compiles is optimised too, at its crate's own level (`_build_script_opt` in
  projects/monorepo/buck/rust/third_party.bzl): SQLite at `-O0` made every server and host query slower.
- **Compiles are the larger cost.** Before making a dependency of every app heavier, count it
  thirty times, once for each app and app test module that compiles it, unless it lives in a
  library (projects/be3/guides/app_libraries.md): a crate only tests use belongs in the test library, so
  each test module does not link it again.
- **A changed painting costs its test a second run.** When a test makes a painting that is new
  or differs from the accepted one, and in CI for every painting a pull request changed, the
  test runs once more and its paintings are compared again (`_again` in projects/monorepo/buck/dev/test.bzl), once
  per build of its code. A test whose paintings change with most changes doubles its cost.
- **What stays costly becomes thorough.** A test that costs tens of CPU seconds a run however it
  is written, and that most changes rerun, carries `THOROUGH` and leaves verify for
  `./scripts/verify --thorough`; add it to the list in projects/monorepo/guides/buck2.md with its cost.

## Ideas set aside

Each helped but works around a cost rather than removing it; kept for when nothing better is
left: projects/be3/decisions/page_teardown_runs_during_the_frame.md,
projects/be3/decisions/system_allocator_over_jemalloc_or_mimalloc.md,
projects/be3/decisions/accessibility_tree_always_built.md, projects/be3/decisions/no_idle_time_glyph_prerasterizing.md.
Measured and not worth their code: projects/be3/decisions/reactive_scopes_keep_their_simple_paths.md.
Crate splits and cut edges measured for what an edit rebuilds, and how to measure one:
projects/be3/decisions/no_crate_splits_inside_dependency_chains.md,
projects/be3/decisions/app_tests_compile_with_their_app.md,
projects/be3/decisions/native_test_binaries_link_statically.md.

**Optimising more of the guests' code.** Of a scroll step's 1.2 to 1.6 ms in an app, a quarter to a third runs
in code Liftoff compiled, with its frame setup, and half of what builds a list's row. None of it is code the
cache lost: 95 % of those samples are in functions no earlier start optimised, as they run a few times a
frame or less and never use up V8's budget. They are some 400 functions, the ten costliest of them a tenth
of it, so none stands out. Measured in December 2026, three alternating runs each, with `TIERING_BUDGET`
(be-wasm-host's `cache.rs`) following the flag, as a cached module otherwise gets V8's default budget back;
left as it is, as optimised code took the time over instead of saving it:

- A half, a quarter and an eighth of the budget (`--wasm-tiering-budget`, 13000000 by default) make a swiped
  list's or note's step cost 1, 4 and 4 % less, taken against the host's own threads in the same run. A list
  swiped to rows it has yet to build gains the same 4 % from an eighth, though Liftoff's code falls from 28 %
  to 8 % of the samples there. The frames late in the first second of each start stay late. At an eighth the
  first second after an install has twice as many of them, V8's threads work 0.5 to 0.7 s more in the first
  minute, the code cache takes 20 to 24 MB instead of 13 to 16, and the process 15 to 50 MB more.
- `--no-wasm-inlining` leaves out the frame setup (0.15 ms), but the code around it takes more in turn: 0 to 8 %.

**Making pipelines on other threads.** Vello has nine for each target format and a first frame draws with
two, which our overlay of it makes as they are first drawn with (third-party/rust/overlays/vello_gpu): the
longest frame of a warm start went from 0.3 s to 0.1 s on lavapipe. That left about 25 ms for threads to
take off it, for error scopes and simulated runs that would have to wait for them.

**V8's worker threads behind the frames'.** On Linux they run at the frame threads' priority, and an app
opened with no code cache has them all busy for seconds, so its frames wait for a core: some 100 times
over 4 ms in ten seconds of panning, 12 ms at the longest. Measured in December 2026 (`app-starts`, three
cores, ten to fifteen starts each way, five on the busy machine) and left as it is:

- A nice value 10 higher shows the board after 3.1 s instead of 4.1 with no code cache. With one, on a
  machine busy with four other processes, the workspace shows after 3.9 s instead of 2.5 and the longest
  frame goes from 127 ms to 393: what the workers don't get to, the threads that draw compile. `SCHED_IDLE`
  is worse there with no cache too.
- What a frame waits longest for is the lock on the process' memory map, for a page fault, while a worker
  grows its heap with `mprotect` a few pages at a time (glibc's `malloc`). Heaps made whole at once
  (`glibc.malloc.top_pad`) took five of six `mprotect` calls away, and starts and steps were no faster.

**What a start compiles.** V8 keeps only optimised code (be-wasm-host's `cache.rs`), so a warm start
compiles some 30,000 functions with Liftoff in the background, 2 to 3 s summed over its threads. Measured in
December 2026 (`app-starts`, short sessions, three cores) and left as it is:

- A start really calls 25,000 of them, so listing only those the last start called saved nothing
  measurable, and needs V8's private entry layout. After a long, varied session, or with fewer cores, it might.
- Compiling none ahead moves the work onto the threads that draw: frames of 200 ms instead of 40.
- No crate or step of the start stands out: beui_reactive's closures, one set for each component, are a
  quarter of the functions and 15 % of the time, be_host_stack and be_block_client 4 %, and wasmparser, which
  wasmi reads a game's rules with, under 1 %.
- V8 undoes optimised code that met another indirect call's target 2 to 4 times a start, 1 ms or so each.
  What `--no-wasm-deopt` costs in every frame was not measured.
