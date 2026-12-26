# The test host

The test host runs be-host's root path in process for host tests: be-root, the block stack's
instance, type modules and apps (the same wasm the product runs) in rounds under one scheduler and
a virtual clock, with be-server in the same process over in-memory connections, so a test does the
same thing every run however loaded the machine is. Which tests run on it and which on a be-host
process, and the holds a test uses, are projects/be3/guides/testing_a_gui.md's (The test host or be-host); this
guide is how it works, for fixing it or a test that fails on it.

It leaves out the platform adapters (winit, DRM, the web page, Android), input normalization,
compositing into real windows, program windows (Wayland, X11, Windows), the capabilities be-host
serves (its `net`, its timers), threads interleaving as they do in production, and the web, where
each instance is a web worker: a smaller set of host tests on be-host keeps testing those.

## Settled, from the executor

be-wasm-guest-host's `thread::spawn` runs each guest on a thread of its own, fed by an `Order`
channel and reporting `Event`s; be-wasm-sandbox-host and
be-wasm-root-host spawn every instance through it and relay the frames instances send each other.
Together they are the executor, which knows what is left to do:

- **Steps:** an instance with a step to run (a spawner's frames, a capability answer, a wake of its
  own) or one running.
- **Open ops:** each op an instance started and has had no answer to, read from the frames relayed
  (`be_wasm_ops::open::OpenOps`, one per channel).
- **Timers:** a capability sleep, which counts once it is due on the frame clock.
- **Completions held:** none on the GPU. A paced GPU (`be_wasm_gpu_host::Gpu::pace`) delivers every
  completion at the app's next poll, waiting for any not finished, and never wakes the app.

Not every open op is work: a watch answers when something changes, a parent waits on its child's
next frame, a socket listens for pushes. Each method says which it is (`be_wasm_ops::OpKind`, in
its interface's `METHODS`), and each op's `Start` frame carries its method's, which
is what a relay reads, so a host tells the ops of interfaces it knows nothing of apart:
**awaited**, the default, counts until answered; **standing**
(`#[standing]` on an `#[interface]` method, and every
resource's constructor and `*Watch`'s `next`, so a resource named `*Watch` that is not shaped as
a watch is refused) never holds up settle; **told** (an `fn` that answers nothing) is open on
neither side. Settled is: no step to run or
running, no awaited op open, no timer due, no completion held, and a frame asking for no other.

What the executor cannot see is counted where it is:

- **A real server.** Only the block client pairs a request with its answer, so it counts each
  request to the server as awaited until it is answered or the connection is declared lost, by its
  own timer (`Connection::awaited_requests`). Requests inside `be_block_client::out_of_step` (what
  reads again what the device holds) count as out of step, not busy; `synced` stays a question the
  stack answers.
- **Native work be-host still does itself** (the block stack on the page) keeps its
  `busy` lists.
- **What comes from outside the process** (Wayland and X11 programs, the OS): `pause` before a
  `shot`.

## Rounds

The test host steps guests in rounds (be-sim, be-wasm-guest-host's `thread::Pacer`):

1. Every instance with a step to run steps, each on its own thread, in parallel.
2. What each sends meanwhile (op calls and answers, capability requests, frames for its spawner) is
   held at the round's barrier, not delivered.
3. Once every step returned, the scheduler delivers what was held in a fixed order (by instance,
   then by the order each sent it).

A step an instance woke itself for is one it has ready like any other, run in a later round even
while what an earlier one sent is still held back (a hold, a seed). Holds kept within the frame
(drive's `holds within-frame`) are released once no instance but those held back has one.

A step depends only on its instance's state and what it was handed as the step began, so which
thread finished first changes nothing, as long as nothing a guest reaches during a step is shared
and changes: what it calls into must be its own (its memory, its directory, its seeded
randomness), fixed for the round (the virtual clock, the staged files), or a request held to the
barrier. Known ways to break that: an id handed out from a counter shared across instances during a
step (an instance numbers its own, as be-wasm-gpu-host's generations do); GPU submissions on a
shared queue where one guest reads what another wrote; a directory granted to two instances; a
cache whose hit or miss a guest can see. Rounds run steps one at a time or in parallel with the
same trace, which is how a break shows: a test that compares the two traces (as be-block-type-host's
type module test does) fails.

A capability's answer reaches an instance through its spawner: under the test host, from the server
in process, which the rounds poll before their guests step, so which round a guest hears it in
depends only on the guests' steps. be-sim's `net` answers in the step that asked, for a granted
instance tested alone.

**The root under rounds.** The root runs inline on the test's thread, as be-host runs it
(be-wasm-root-host's `Core`), between rounds: under `sim` its frames run rounds until it answers,
rather than waiting on wall time, and a frame's deadline passes once nothing is left to run.

## Seeds

- **verify runs one canonical schedule**: every ready instance steps each round, nothing is held
  back, and the merge order is fixed, so the schedule follows only from who sent what to whom.
- **`stress NAME --seeds N` explores** by holding a ready instance back a round or more, as a slow
  thread would. Each decision is a hash of the seed and a stable name for it (the guest, the method,
  the call's number among that guest's calls of it), so a change in one app leaves the decisions
  about others as they were.
- **A seed that fails becomes a test that states its holds.** `stress --seeds` prints the calls it
  held as `GUEST METHOD CALL ROUNDS`, which drive's `hold` lines hold again on the canonical
  schedule. They say which calls landed late, not how the seed ordered what landed within a round,
  so the count can differ.
- **A frame's deadline is a number of rounds.** A seed also gives each root frame a deadline in
  rounds or none (`Schedule::frame_rounds`), past which the frame draws with what it has, as a slow
  thread's answer makes it, so frame counts vary under seeds. A test that counts frames keeps its
  holds within the frame (`holds within-frame`): no frame then has a deadline in rounds, and what a
  frame held is released as it ends (`Pacer::frame_done`). Seeds still reorder what lands within a
  frame, and the frames a test counts hold under every seed
  (`a_keystroke_into_a_text_shows_in_its_own_frame_under_every_seed`, seeds 1 to 100).
- Tests assert on settled outcomes (`paint`, `wait`), which a correct program reaches under any
  schedule. A test that counts frames or steps changes when a hop is added, which is the point of
  it; keep such tests few.

## The test host

```
test (Rust, in process)
 └─ be-host's RootShell, stepped by beui's `Stepped` (beui-platform-headless's testing),
    drive's commands answered by beui-layer-drive, under `sim`
     ├─ root (be-root), stepped inline between rounds          be-wasm-root-host, `sim`
     │   ├─ the block stack's instance ─ type modules          a thread each, in rounds
     │   └─ the shell and apps                                 a thread each, in rounds
     ├─ capabilities: timers on the virtual clock, files in a temporary directory per root,
     │   `net` to the server below over in-memory streams
     └─ be-server on a current-thread tokio runtime with paused time, polled by the rounds
be-sim-host: builds the seams above (rounds, the server and its dial, the directory, the clock)
```

The host under test is be-host's own root path, `RootShell` (projects/be3/crates/be-host/src/root.rs), stepped
in process (`be_host::testing`), so drive's command set, settle, `synced`, the tree, input, paint,
the lock, the clipboard, file dialogs and the platform calls are be-host's and beui-layer-drive's
own code, not a copy. be-sim-host builds only the seams `RootShell` takes under `sim`
(`testing::Seams`): the rounds, the in-memory server and its dial, the other hosts a test answers
for (`HostTest::serve_web`), a temporary directory, the virtual clock's origin and its pinned wall
clock, the root app and the dev workspace it opens, if any. projects/be3/crates/be-host-tests/src/in_process.rs runs it for `HostTest`.

- **The clock.** Everything reads the virtual clock: the root's frames and their deadlines, the WASI
  clocks every guest reads, granted timers or not (`sandbox::Config::clock`), timers, the root's
  sleeps, and the server's tokio time. It is held and pinned before the root starts
  (`RootStart::clock`). Only drive moves it (`clock_moved_by_drive_alone`). A step that
  runs past `STEP_TIMEOUT` is still interrupted on wall time, which only fails the test.
- **Randomness.** Each guest draws WASI's `random_get` from a stream of its own, seeded from
  `Setup::seed`, its name and how many of that name were loaded before it (`Pacer::seed`), so its ids
  and keys are the same every run and under every schedule's seed. Only a pacer gives an app such a
  seed, and only a test has a pacer: everywhere else an app draws the operating system's randomness.
  An app with such a seed reads no real time either, whatever it is granted (`Wasi::app`): a clock its
  host has not held or pinned stands at zero, and its files say no times.
- **Not yet.** A socket's or fetch's call reaches the polled runtime in the order the guests' threads
  made it, not the order they joined; two guests that each spawn an app of one name in the same round
  take its places and seeds in whichever order their threads get there; and the server's push key is
  ring's, drawn from the system, so its bytes differ between runs.
- **The server inside.** be-host-server's test `Server` with `Transport::Memory` runs be-server over
  streams in memory (`be_server::listen::memory`) on a be-sim `Polled` runtime, current-thread with
  its time paused, which the rounds poll until nothing is ready before their guests step, and whose
  clock only `Polled::advance_to` moves, from one timer due to the next, each at its own moment. It is seeded (`be_server::outside::Outside::seeded`): its
  ids and secrets come from the seed, its time of day from that clock, and its file work runs in
  place on the polling thread. Its `select!`s are `biased;` (a connection takes pushes and its
  client's frames in turn by a counter, `in_turn`, so neither waits behind every one of the other)
  and its hub and session registry keep
  their clients in ordered maps, so what a client is sent follows from what happened. Devices
  connect through `Server::connect`, a pipe each, which `Server::offline` cuts and refuses while
  away; its `stall`, `hold_new` and `cut` act on those pipes as on a process's relays.
- **Drawing.** Under `Seams::gpu` (`Options::gpu`) the window is drawn offscreen on lavapipe, and
  the root and its apps draw on that device as they do on a window's; otherwise they draw on a noop
  device. Either way each guest's gpu is paced, so when a pipeline or a map is ready changes neither
  the rounds nor the pixels.
- **Paintings.** be-host composes a window's painting from the display lists the root's surfaces and
  its apps' screens painted (beui-root-painting's `decode` and `compose`), not from pixels: with no
  GPU the layers paint, and a texture paints as its shape.
- **Several hosts in one process.** Each runs on a thread of its own, a be-host of its own
  (`be_host_base::shell`, which its thread enters): its notices, panic reports, wakers, unsent saves
  and granted instances are kept by it, never in a plain process global. A thread a be-host spawns
  works for the process's own until it enters its spawner's.
- **Holds.** A paced guest's thread tells its gate which methods its step's frames started, and
  be-sim holds back what that step produced at the barrier, by its guest's name, the method's
  (`package/interface#method`) and the call's number among that guest's calls of it (`Hold`). A test
  holds one by drive's `hold APP METHOD CALL ROUNDS` (`Program::hold_call`), and the holds a seeded
  run made (`Rounds::holds_made`), held on the canonical schedule, give the same holds again.
