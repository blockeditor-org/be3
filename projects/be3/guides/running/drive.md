# Driving a program with `drive`

Every beui program can run headless and be driven from the shell: read what is on screen as
text, click and type by name, wait until it settles, take screenshots and paintings. This is
how to see a change working in the real program.

    ./scripts/buck run //projects/be3/crates/be-host:dev
    source ~/.cache/be3/dev/env
    drive tree

`:dev` exists for be-host (signed in, personal organization open on My files), beui-demo
(`//projects/be3/crates/beui-demo:dev`, env in `~/.cache/be3/beui-demo/env`) and be-launcher
(`//projects/be3/crates/be-tool-launcher:dev`). Each builds the program, starts it with no window and returns
once it has settled; running it again restarts it, which is how to pick up a rebuild. The `env`
file puts `drive` on `PATH`, pointed at that program. `drive help` lists every command.

## How it fits together

drive is a layer, projects/be3/crates/beui-layer-drive (projects/be3/guides/beui/programs.md, Layers), sitting in the
stack every platform's runner carries, so its input lands among the platform's own events and
everything above it (the document, be-host's app host, the Wayland compositor) runs as it does
in a window. `Drive`'s doc comment describes the session and its taps. Natively the run
functions serve it on a Unix socket; be-host's web build serves it through its `automate`
export (projects/be3/guides/running/web.md).

A command goes where it can only mean one thing:

- the session's own: `settle`, `synced`, `offline`, `pause`, `clock`, `hurry`, `frames`, `close`,
  `network`, which tells the program its network changed (`Lifecycle::NetworkChanged`), as a
  platform does when it comes back, `background` and `foreground`, which put it out of sight and
  bring it back as a phone does (`Lifecycle::Background`), and `lose-gpu`, which destroys the device the wgpu renderer
  draws with, as a lost GPU is, and settles once the program goes on on the one opened in its
  place;
- reading the program: `tree`, `ids`, `find`, `paint`, `overflows`, `windows`, `actions`, ...;
- the platform's side, below every layer: `shot`, the file and save dialogs drive stands in
  for, the clipboard, resizing the headless window, focus, files dragged in;
- input (pointer, touch, pen, keys) and `state`, which reach the program.

A headless run has no X or Wayland display and no audio server (`PULSE_SERVER` names a socket
that is not there), so what it paints does not depend on the machine. It never exercises the
platform underneath: winit's key translation, the system clipboard and file dialogs, the
swapchain, real input methods. For those, run in a window (projects/be3/guides/running/native.md).

## Starting any beui program

beui's native run functions read these variables (Android reads none), so any program can be
driven without code of its own:

- `BEUI_PLATFORM`: `winit` (default), `headless`, or one the program lists (be-host's `drm`).
- `BEUI_LAYERS`: layers between the platform and the program, nearest the platform first:
  `space`, `xr`, `drive`. Each `drive` is a tap of one session under the layer above it.
- `BEUI_HEADLESS_WINDOW=WxH[@SCALE]` (1100x720) and `BEUI_HEADLESS_SCREEN=WxH`, headless only.
- `BEUI_HEADLESS_DISPLAYS=WxH[@SCALE],WxH[@SCALE]...`, headless only: displays side by side, the
  main window the first's (projects/be3/guides/beui/platforms.md, Windows).
- `BEUI_HEADLESS_TOP_LEVELS=1`, headless only: opens top-level windows on request, as a phone
  does (projects/be3/guides/beui/platforms.md, Top-level windows).
- `BEUI_HEADLESS_EPAPER=1`, headless only: an e-paper tablet, as the PineNote is
  (projects/be3/guides/pinenote.md): no keyboard attached, a touchscreen, the E-paper theme and
  instant motion.
- `BEUI_RENDERER=none`: headless with no GPU. Frames are laid out and painted but not drawn, so
  `drive paint` works and `drive shot` does not; be-host's root and apps then get no device and
  draw nothing either (`be3:root`'s `host.draws`), and only paint.
- `BEUI_DRIVE_SOCKET=PATH`: the socket drive answers on, required with `drive` in
  `BEUI_LAYERS`. It works in a window too.

`be-drive launch` (projects/be3/crates/be-tool-drive), which every `:dev` runs (`headless(...)` in
projects/be3/buck/program/drive.bzl), sets all of these, waits for the program to settle and writes the `env`
file. Arguments after `--` go to it:

- `--fresh` deletes the program's data first; `--stop` stops it.
- `--size=WxH[@SCALE]`, `--screen=WxH`.
- `--latency=MS` adds MS to every round trip to the server. `settle` does not wait for the
  server, so wait for what should appear. be-host's `:dev` signs in to a local account, which
  has no server (its history, for one, is what the device holds), unless it is given
  `--dev-workspace=URL` and `BE_ROOT_SECRET` (a token the server issued for a device of the
  account), as projects/be3/crates/be-host-tests does for a test's server.
- `--pin-clock` starts the wall clock at the moment tests use (2026-03-02 09:41 UTC) in UTC,
  moving with the program's clock. Without it `:dev` runs on real time.
- Anything else goes to the program, such as be-host's `--desktop` (projects/be3/guides/desktop.md).

Output goes to `~/.cache/be3/NAME/app.log`. `BE_DRIVE_DIR` moves that directory, for two copies
at once; keep it short (`/tmp/be3-123`), since the socket inside it must fit a Unix socket path.
`drive --socket=PATH` or `BE_DRIVE_SOCKET` picks the program a command goes to.

be-host shows a crash report from its last run (`last-panic.txt` in its data) on its error
screen at the next start, which is where `:dev` then settles; `drive tree` reads it.

A program that hosts programs (be-host `--desktop`, whose compositor is be-host-wayland) gives
drive the environment a client needs: `drive exec PROGRAM [ARGS]` runs one inside it, and
`eval "$(drive env)"` sets that environment in the shell.

For tests, `be-drive run` (and `be_tool_drive::Driven` from Rust) starts the program with fresh
data and a pinned clock, runs the commands on standard input, and fails unless every command
succeeds and the program exits cleanly. projects/be3/crates/be-host-tests uses it (projects/be3/guides/testing_a_gui.md, 6).

## Reading the screen

`drive tree` is the accessibility tree, one node per line, indented under its parent:

    Window "be-host" at 0,0 size 1100x720
      Dialog "Invite member" at 360,180 size 380x300
        TextInput "Email address" focused at 380,260 size 340x36
        Button "Send invitation" at 380,420 size 116x36 #invite.send
      Pane "Checklist" at 253,51 size 837x608
        CheckBox "buy milk" toggled=True at 307,307 size 624x18

A line names the node's role, its label, then any `value=`, `description=` (what a screen
reader says after them, such as a menu item's detail), state (`toggled=`, `disabled`,
`selected`, `focused`) and test ids. Coordinates are pixels from the window's corner. In be-host, and under a root in its place, each app region is a `Pane` (projects/be3/guides/apps/editor.md, Accessibility) named
after its app, holding the nodes its editor describes, so apps read like the host's own
controls. An app's anchored view (a menu or popover past its frame) is an untitled container
beside its `Pane`, as is a dock bar of an app's tools.

Under a root, which be-host always runs, the tree past
be-host's window node is the root's (`frame-done.accessibility`):
an untitled container for each layer it draws, in z-order, holding what its own surface
describes or what the app on that screen does, so test ids and labels read as they do in be-host.
A press by name lands at the point the tree says. Other accessibility actions (`a11y`) reach the
root, which does each where its node is, as be-host does an app's (`be3:root`'s `input.act`).
Revealing a target a scroll cuts is not known to work there: scroll to it first (`drive scroll`).

- `ids` lists every test id and where it is, apps included. Test ids are the steadiest names.
- `find TARGET` says where a target is; `find TARGET reveal` scrolls it into view first, and
  `find TARGET shown` says where the part of it that shows is. `reveal`, `shown` and `not` are
  words of their own: quote a target that contains them.
- `hit TARGET` says what a press there would reach, innermost first, and what it would dismiss:
  use it when a press goes to the wrong place. It sees the host's document only; be-host under a
  root answers instead with the root's layer a mouse press there reaches as the root's router
  routes it (claims with the modifiers held, a press already held), and that layer's
  placers (`Program::ask_hit`, `be3:root`'s `paintings.hit`).
- `comps [--internals]` is the host document's component tree, as the inspector's Comp tab.
- `state` is what the tree does not say: window size and focus, the cursor, held keys and
  pointers, IME composition, open dialogs, and `settled` or `busy:` with the reasons.
- `frames` gives the frame count and the longest frame since it was last asked, with each app's
  steps on a line of its own. The window's and `root passes` are wall time, for benchmarks
  (projects/be3/guides/performance.md). `app rounds` counts how often the root asked its apps for
  frames, which draws an app at most once a round. An app's step is the CPU time of the thread that ran it
  (wall time on Windows and the web), so a test can compare steps on a busy machine. Its pixels
  painted are what its presents changed but for what a scroll moved, which is copied (none on the
  web, or without a GPU). The `input`
  line says how many frames after input, and how long, what shows first changed, at the most, and
  how long after the last input it last did.
- `record start DIR` draws every frame, live clock and all, until `record stop`, keeping each
  one that changes what shows as a grey PGM, and a line per frame in `frames.tsv`: when, whether
  it animated, whether input was held or let go, and the pen's samples (projects/be3/crates/beui-layer-drive's
  `record.rs`). `drive epaper DIR` reads it back as an e-paper panel would draw it, paced as
  beui-platform-drm's `epaper.rs` paces it (projects/be3/crates/be-tool-drive's `epaper.rs`): every update
  drawn in the slow four-grey mode, the same place drawn so twice in a row, a state drawn over a
  frame or two later, and pen samples inked in a later frame than theirs or never; `--strips` saves a
  picture of each. Under a stopped clock two frames at one time count as drawn apart, the first
  settled: what lands in the second was late, however soon it came.
  Drawing each frame makes frames slower than a person would see them, so record a release
  build (`-m release`) and repeat a gesture once its apps' code is warm.
- `actions [all]` lists the command palette's actions where focus is (projects/be3/guides/beui_keyboard.md).
- `shot FILE.png [TARGET] [in WINDOW]` is a PNG of what the platform shows (under space, the 3D
  view), of the main window or the one another display shows.
- `paint FILE.paint [TARGET] [in WINDOW]` is a paint snapshot (projects/be3/guides/testing_a_gui.md, 4) with
  every app's painting where the host composites it, which compares exactly where a PNG would
  not; `paint FILE.png` draws it flat. What an app draws through its own `Drawing`
  is a placeholder; a Wayland window paints what its program drew.
- `overflows` lists what the window shows out of bounds, host and apps included.
- `running` lists what the program runs (`Program::running`): under be-host's root, each editor
  the root opened, as its app, its block and the root's instance it runs in (`APP BLOCK in N`),
  which a test reads to see an editor closed or which editors share an app, then each app that
  stopped since the root started, and why (`APP stopped: WHY`), though what it showed opened again.
- `opened` lists the links the program had opened in a browser (under be-host, a browser sign-in's
  and an app's too), which a program without a screen keeps rather than opens.
- `memory` lists the memory the program holds (`Program::memory`), `NAME BYTES` a line: be-host's
  resident memory (`resident`), then each wasm guest's linear memory by its name, then the
  pictures it keeps of its apps' views, shown or not (`pictures`), which a test reads to bound
  what something costs (a large dropped file, a closed tab) and to see who holds it.
- `performance` prints how the last frames went (`Program::performance`): be-host's performance
  report (projects/be3/guides/performance.md, The performance report). A stopped clock's frames are not in it.

## Targets

- `#TEST_ID`, or `#TEST_ID+X,Y` for a point inside that node;
- `X,Y` in the tree's pixels, or `X,Y,W,H` for an area;
- `#TEST_ID > TARGET` for a target within that node, such as one of two rows that read the same:
  `'#file-tree.files > TreeItem "Plans"'` is the row of the files, and with `#file-tree.page` that of
  the page beside them. Text that ends in a quoted name may stand for the node too:
  `'TreeItem "My files" > Button "New here"'` is the plus of that row;
- text in one line of the tree: `'"Send invitation"'`, `'Button "Create"'`. A match inside
  another match is the same target; unrelated matches are an error that lists them.

Targets are found in the main window; `in WINDOW` at the end of an input command or `shot` picks another
from `drive windows` (each display's window in a login session, say). A press gives the window it
lands in the keyboard, as a platform does.

A command that presses, points or types at a target first scrolls it into view when a scroll
hides or cuts it (the accessibility `ScrollIntoView`), then aims at the middle of the part that
shows. It aims at where the target is when the command reads the tree, and the press lands frames
later: a target still moving (a sheet sliding up as it opens) has moved by then, and the press
can land beside it, or outside the sheet and close it. Wait for it to settle first (`settle`, or
`pause` with the clock stopped). beui itself takes a press where things are drawn as it takes it
(beui-host's `a_tap_on_a_sheet_still_sliding_up_lands_on_the_row_drawn_under_it`). `shot` and `paint` reveal and crop the same way. `BeuiTest::click` does the same.

## Acting

    drive click TARGET [right|middle|double]
    drive down TARGET; drive pause 600; drive move TARGET; drive up
    drive drag FROM TO [STEPS] [BUTTON]
    drive wheel TARGET 3            drive scroll TARGET 300       drive zoom TARGET 2
    drive tap TARGET                drive pinch TARGET 2
    drive touch down 0=A 1=B; drive touch move 0=C 1=D; drive touch up
    drive pen draw FROM TO [STEPS [PER_FRAME]]
    drive type 'buy milk'           drive key ctrl+z Enter shift+Tab
    drive ime compose ni; drive ime commit 你
    drive act ACTION_ID [PANE]      drive a11y TARGET [ACTION [VALUE]]
    drive back                      drive back left|right; drive back 0.4; drive back commit|cancel

`click` on a disabled control fails, naming it, with the primary button: `wait` for it to be
enabled, or press a point in it (`#TEST_ID+X,Y`), which is pressed whatever is there. A disabled
text area takes the click, as what is around it hears it.

`back` alone is a whole system back gesture from the left edge, as a phone's swipe or back
button gives (projects/be3/guides/beui/overlays.md, Back and `BackSlide`). `back left` or `back right` starts
one from that edge and holds it; `back PROGRESS` (0 to 1) moves it there, starting one from the
left if none is under way; `back commit` ends it as invoked, `back cancel` as cancelled, so a
test can stop part way and see what the gesture previews. While nothing the program shows goes
back, a gesture is refused, as a phone's back leaves the app then and never reaches it.

`pen draw` packs PER_FRAME samples into each frame, as a fast stylus or a backed-up program
delivers them. `motion DX DY` is relative motion for a locked pointer. `a11y` acts through the
accessibility tree, the path a screen reader takes. `drive -` reads commands from standard
input, one a line, and stops at the first that fails:

    drive - <<'EOF'
    click "Add a root block"
    wait 'Pane "Checklist"'
    shot checklist.png 'Pane "Checklist"'
    EOF

## Waiting

Every input command waits until the program settles, then prints the tree's changes as `-` and
`+` lines (`--changes=N|all|0`). `--no-settle` answers after the frame that took the input, to
see the program part way through something. On a session command (`settle`, `clock`, `hurry`,
`present`), `--no-settle` answers after one frame rather than once the program settles; `paint`, which
paints the settled frame, under `--no-settle` paints the next frame as it is, or the first one
after that the program has answered the painting in (be-host under a root, which asks its root
for what its surfaces painted: `Program::painting_pending`). A root that never answers makes it
time out, busy naming "owes a painting". With the clock
stopped and `step on`, a test steps frame by frame with commands (The clock, below). A command gives up after 30 s
(`--timeout=SECONDS`) and names what kept the program busy and how many frames it drew meanwhile:
none or hardly any is a program nothing woke, or one stuck in a frame, and many is one that
never came to rest or was slow.

A program has settled once a frame asks for no other and `Program::busy` gives no reason.
Under the root (be-host's default), what runs as wasm reports itself: be-host is busy while an
instance or app has a step to run or running, while an op between two of them, or between one
and the host, is awaited and unanswered (named by who it is between and its method,
`package/interface#method`; a standing op, a watch or a stream that answers when something
changes, never counts: `#[standing]`, projects/be3/guides/test_host.md, Settled, from the
executor), and while a sleep of an instance the root granted timers is due on the frame clock.
On the page, what be-host handed the root (a press) counts until a frame of the root's takes
it in: a page frame that shows a frame the root answered after the one before steps it with
nothing, and asks for the next at once.
What be-host does natively says its own reasons, as below.
be-host is busy while an app starts, owes a frame or has unanswered input, while an editor on
screen waits for content (its own block's, or a block it watches beside it, such as the text
app's view state: one that is offline and not cached keeps `settle` waiting), while an account
request is pending, and while the block store has work queued or edits to journal, or, while
hurried, to seal (unhurried, a type module seals after a quiet spell, which counts as out of step
instead). Loading a listing the server never answered (a folder's children, what links to a
block) is busy too, but reading one again after the server answered it (once this device's
creation or move reaches the server, on a new connection, or for a change the server pushed)
keeps showing what it held, so, like sending the outbox and asking the server for a block's
revisions, it counts as unsynced instead (below), and a connection that silently stops answering
does not hold up `settle` with it. Every other request the block client sends the server
keeps the host busy, named, until it is answered or the connection is declared lost (its ping
unanswered, about 25 s after a silent drop; under the root, on the frame clock the stack's instance
keeps time by, which a stopped clock's `pause` moves past it, below), as does a task of the block store's yet to start
and send its own; requests started inside `be_block_client::out_of_step` (what keeps the device
in step with what it holds already: sending the outbox, reading listings, revisions and trees
again, a summary read again, catching up redactions and log heads) count as unsynced instead. A command that needs the server still runs in the
block store's loop, so the commands queued behind it keep the host busy until it is answered or
the connection is declared lost; the busy reason names the step the loop is in. It is never
busy on its error screen.

The block store's reasons for `busy`, `synced` and `offline`, with its transfers under way, are
the root's to say (`be3:root`'s `status.in-step`, answered as it changes), which be-host asks and waits on
beside its own reasons, only while a driver waits for it (`Drive::waits`: always while hurried, and
with `hurry off` while a command waits, so what it times costs what it costs a person): be-root says what the stack's instance it reaches said last (`be3:stack`'s
`in-step`). Until the root first answers, be-host is busy saying so. A hurried stretch reaches the instance as `Lifecycle::Hurried` and `Unhurried`,
and while it lasts the instance seals what its blocks owe as each of its steps ends.

`drive synced` waits for more: settled, and `Program::out_of_step` gives no reason. be-host gives
one while its block store is not connected, has edits waiting to be sent, reads a listing again, or
has yet to ask for what changed since it connected (what it asks for arrives by push after); it
fails on a program with nothing outside its window to keep in step with. With the clock stopped, a
program quiet but still out of step may be waiting on a timer of its own (be-host's type modules
seal after a quiet spell and back off before retrying, on the frame clock): once nothing is in
flight that could still make progress, `synced` moves the clock to `Program::in_step_due`, the
soonest such timer, as `pause` would. be-host gives one only while its block store waits on nothing
but a type module's timer for being in step (not a read's retry). With `hurry off` and the clock
running, `synced` waits out that quiet spell (30 s after the last edit), so turn `hurry on` or stop
the clock before it. `drive offline` waits until `Program::offline` says it knows it is not connected, as
after its network went away. A device waiting to reconnect tries again only when its wait runs out,
so after its network comes back `drive network` first, as projects/be3/crates/be-host-tests' `HostTest::online`
does.

Work the program cannot see is not waited for:

- A server push: use `drive wait TEXT` or `drive wait not TEXT`, which return once a line contains
  TEXT or none does. `wait TEXT over TARGET` also asks that the node cover a point, for
  something that grows, such as a stroke reaching the pen.
- A hosted Wayland or X11 program redrawing after input (projects/be3/guides/desktop/wayland.md, Frame
  pacing): the tree does not show what it draws, so `drive pause 200` before a `shot`.

### The clock

`drive clock stop` stops the program's clock. Time then passes only with `drive pause MS`, one
frame at a time, so an animation can be captured at any point the same way every run and a
program that animates forever still settles. A pause runs its frames at once, costing only
the frames, not the time it names. With the clock stopped, it runs each frame only once the program has nothing to wait
for, such as an app's answer to the one before, so what apps report across threads of their own
does not depend on how fast they are. A wait on something outside the process is not waited for
(`Program::waits_on_outside`): under the root, once all the block stack's instance is busy with
waits behind a request the server has yet to answer (`in-step.on-server`) and nothing else but
the ops awaited between the root's guests is busy, the pause moves the clock on, as a server's
answer comes when it comes. So a pause can pass a connection's ping timeout and see it declared
lost; a test that means to wait for the server's answer says so (`synced`, `wait TEXT`) rather
than pausing. `drive clock run` restarts it.

With the clock stopped, be-host starts each frame only once, within `STOPPED_CLOCK_FRAME_BUDGET`
(10 s), the block store has run every command sent to it that it does not hold for the server,
its type modules have settled, and every app is idle, steps it woke itself for included
(projects/be3/guides/apps/runtime.md, Settling); under a root, also before each of the root's passes, once
every app the root spawned finished its steps (be-wasm-root-host's `Root::finish_app_steps`),
so an app's answer to a key lands in the same frame however loaded the machine is. The block
stack's instance serves the root as be-host served it, between passes: what it sends during a
pass waits in the root's sandbox until the next pass starts (be-wasm-sandbox-host's
`Server::pass_starts`), and the host decides whether to pass the root again only once the
stack finished its steps, so a stack's answer never reaches an app part way through its frame. Frames the
program asks for still run between commands, so which command's frame takes in what a thread
did meanwhile depends on how soon that command came. `drive step on` stops that: with the clock stopped, no frame runs between commands (the
drive layer holds them, `Layer::holds_frames`), and a command that does not settle
(`--no-settle`, `state`) runs one frame. What comes from outside the process (the server's
answers, another device, a program in the desktop's compositor) still lands when it lands.
Measured by recording each frame of opening a document on a phone under `present late` with
`step on`, the recording varied in 7 of 30 runs before the root took in what its apps send unasked only
as its next frame starts while the clock is stopped (projects/be3/guides/apps/runtime.md), and in
none of 50 after.
Leave it off where another device in the test needs this one between commands: a held device serves no
hosted block, so a wait on the other device's side times out. `drive step off` lets frames run
again. With the clock stopped:

- a menu or sheet that closes stays in the tree until its animation ends, so `wait not` after
  closing it needs a `pause` first;
- anything else timed (an app's frame timeout, a type module grouping edits into an undo step,
  the sleeps of the instances the root granted timers, such as the block stack's) waits for
  `pause` too.

`drive present late` has be-host take in what each app presents only at the next frame's
poll, rather than as it settles the frame the app laid out in: a frame is then drawn between
an app's layout and its present, as one is when a present misses its frame's deadline, which a
stopped clock never lets happen (projects/be3/guides/apps/runtime.md, Layout and present commits). The root
takes in its own apps' presents the same way (`frame-request.presents-late`), and what they
presented shows from the frame that takes it in on. Busy names
the app whose present is held. `drive present now` takes them in as they come again.

`drive store hold` holds the device's storage, as a slow disk would (`Lifecycle::SavesHeld`,
through the root to the stack's instance): the block store takes no command in, so what the
person changes waits unsaved, and the root shows the slow save's toast once it waits long enough.
Everything the block store is busy with then counts as waiting outside the program, as a silent
server's request does, so a stopped clock's `pause` moves past it; `settle` would wait for good,
so use `--no-settle` until `drive store now` releases it, which settles.

`drive pastes hold` holds what the program reads of the clipboard, as a platform slow to read
it would: a paste asked for waits unread until `drive pastes now` asks the platform, which
settles. Between the two a test moves the keyboard elsewhere, to see where a late paste lands.

`drive hold APP` has be-host hold back what the app `APP` (its id, such as `be3.text`) sends,
as though it were slow to answer: its layouts, presents and calls wait, its last frame stays
shown, and it counts as settled. Its hello, its stopping and a crash are still heard at once.
A name that is not a running app's id is an error that lists the ids it could be, so `hold` can't hold an app before it starts. The host goes
on without it, sending it input and views. `drive hold off` hands over what it held, in order (projects/be3/guides/apps/runtime.md).
The root holds back an app of its own the same way (`frame-request.held`).
`drive hold APP METHOD CALL ROUNDS` holds back one call instead, under a test's rounds (be-host's
root path in process, `be_host::testing`): the CALLth call of METHOD (`package/interface#method`)
the app APP starts reaches what it called ROUNDS rounds late, and what APP sends after it waits
behind it (be-sim's `Hold`). A program that steps nothing in rounds refuses it.
Under a seed a frame may also have a deadline in rounds, past which what is held lands in a later
frame, as a slow thread's answer does natively. `drive holds within-frame` keeps what is held
within the frame that held it instead (no frame has a deadline in rounds, and what a frame held is
released once no app is ready to step, or as the frame ends), for a test that counts frames, whose
frames and root passes then count the same under every seed (be-sim-host's `Setup::within_frame`);
`drive holds across-frames` turns it off.

A driven program takes shortcuts a person never sees so that it settles sooner: be-host seals
edits at once instead of after the usual pause (`Drive::hurried`). `drive hurry off` turns
them off, to time what a person waits for:
`drive hurry off; drive --no-settle click TARGET; time drive wait TEXT`.

## The headless window

- `drive resize 390x844@3` resizes it and sets its scale (a phone's layout);
  `drive resize screen 1920x1080` sets the screen a fullscreen window fills.
- `focus` and `blur`; `blur` cancels every pointer and releases every held key, as winit does.
- `clipboard [TEXT]` reads or sets the window's clipboard.
- File and save dialogs wait for drive: `upload FILE TARGET`, `save FILE TARGET`, `dismiss TARGET`. They
  click TARGET with the mouse, which then hovers what comes there: `leave` on a phone.
- `grab FILE...`, then `move`, `drop [TARGET]` or `ungrab`, drags files in from outside.
- `close` asks the window to close, as its close button does.

## Space and headsets

With other layers in the stack, drive has a tap under each. Input still reaches the program by
default; `--into=LAYER` sends it into that layer from below, as the platform's input would
come: `drive --into=space click '"Save"'` clicks through space's projection wherever the panel
is. Under `--into`, `X,Y` is that place's own pixels. `BEUI_LAYERS=space` on beui-demo's `:dev` runs
`drive,space,drive` (projects/be3/guides/beui/space.md). On be-host Space is no layer but the root its
window shows, so there is no `--into`: a target is clicked where its panel shows it, `X,Y` is the
3D view's own point, and `drive paint` paints the view, its panels blank.

- `drive shot` takes the 3D view; `drive paint` still paints the program's own window flat.
- Space's steering takes keys and motion from below: `drive --into=space keydown ctrl shift w`
  walks. A held walking key keeps frames coming, so the command waits out its timeout and walks
  far; to move a set amount, stop the clock, hold with `--no-settle`, `pause`, and release.
- Holding Escape for 700 ms lets the pointer go; the next click into space only grabs it again.
- `BEUI_LAYERS=xr` puts space on an OpenXR headset (projects/be3/guides/beui/space.md, Headsets);
  `drive paint in platform` paints the 3D scene below space.
- `drive xr left|right ...` works the controllers' lasers (projects/be3/guides/beui/space.md, Lasers):
  `point TARGET`, `trigger 1|0`, `click TARGET`, `squeeze 1|0` to carry a panel,
  `pose X Y Z [YAW PITCH]` in metres (eye height 1.6), `lost`. A laser turned by less than
  0.15 rad is smoothed over frames, which with the clock stopped needs a `pause`.
