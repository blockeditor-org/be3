# A deterministic test host


Two things, the first useful without the second:

- **Settled, from the executor.** Whatever spawns and steps guests knows which have a step to
  run, which ops they started that are still unanswered, and which timers are due. A program is
  settled when none of those is left, so the hand-written `Program::busy` lists go.
- **A deterministic test host.** A host for tests that runs be-root, the block stack's instance,
  type modules and apps (the same wasm the product runs) in rounds under one scheduler and a
  virtual clock, with be-server in the same process over in-memory connections. A test does the
  same thing every run however loaded the machine is.

Why:

- Host tests settle today by asking each part whether it is busy (`Program::busy`: be-host's
  `own_busy`, be-host-runtime's `Runtime::busy`, the block store's `Seen::busy_with`, search,
  transfers, the compositor), and with the clock stopped be-host starts a frame only once the store,
  its type modules and every app are idle (guides/running/drive.md, The clock). Each is a list
  someone wrote, so a new hop between threads is unseen until a test flakes, and a message on its
  way from one part to another is in neither part's state, so every gate reports settled while it
  travels. Both flakes in plans/backlog.md item 60 are of that shape: the keystroke test's second
  wave (the text editor's message to its replica, the rename, workspace-ui drawing again) lands
  while every gate reports settled.
- Once the host is a platform adapter (plans/host_as_platform_adapter.md), everything the client
  does that runs concurrently reaches the host through `be3:sandbox` (spawning and stepping
  instances), `be3:capabilities` (network, timers, files), `be3:gpu` and the interfaces guests
  speak to each other, all `#[interface]`s (be-wasm-ops). Every guest is single-threaded and
  stepped (decisions/guests_are_single_threaded.md), and calls between guests are async ops
  (decisions/guest_calls_are_async_ops_except_local_ones.md), so a step never waits on another
  guest. Whoever steps the guests and relays what they send sees all of it.
- Several devices are several roots on one scheduler and one server, rather than processes.

What the test host does not test, which a smaller set of host tests on be-host keeps testing: the
platform adapters (winit, DRM, the web page, Android), input normalization, compositing into real
windows, program windows (Wayland, X11, Windows), the capabilities be-host serves (its `net`, its
timers), threads interleaving as they do in production, and the web, where each instance is a web
worker.

## Settled, from the executor

be-wasm-guest-host's `thread::spawn` runs each guest on a thread of its own, fed by an `Order`
channel (`Spawner`, `Host`, `Stop`) and reporting `Event`s; be-wasm-sandbox-host, be-host-runtime's
backends and be-wasm-root-host spawn every instance through it, and relay the frames instances
send each other. Together they are the executor, and they record:

- **Steps:** an instance with a step to run (a spawner's frames, a capability answer through
  `HostSteps`, a wake of its own) or one running.
- **Open ops:** each op an instance started (its `OpId` and method) and has had no answer to, read
  from the frames relayed.
- **Timers:** a capability sleep, which counts once it is due on the frame clock.
- **Completions held:** none on the GPU: a paced GPU (`be_wasm_gpu_host::Gpu::pace`) delivers
  every completion at the app's next poll, waiting for any not finished, and never wakes the app,
  whose next step comes only from its spawner.

Not every open op is work: a watch answers when something changes (`be3:stack`'s
`saving(seen)`, `core(seen)`), a parent waits on its child's next frame (`instance.next`), a
socket listens for pushes, an app for its input and a type module for its clock, and a sleep
(`be3:capabilities`' and a type module's `sleep_until`) waits for its time, which counts under
Timers once due, not as an op. Each method says which it is (`be_wasm_ops::OpKind`, in its
interface's `METHODS`): **awaited**, the default, counts until answered; **standing**
(`#[standing]` on an `#[interface]` method, bindgen's `standing` option for `be3:sandbox`, and
every resource's constructor and `*Watch`'s `next`) never holds up settle. The side relaying a
frame reads the open ops with `be_wasm_ops::open::OpenOps`, one per channel, fed every frame
either way, which looks each op's kind up by its method id.

Settled is then: no step to run or running, no awaited op open, no timer due, no completion held,
and a frame asking for no other. drive's rules stay: a guest that keeps waking itself (an
animation) never settles while the clock runs, and does with it stopped.

What stays outside the executor:

- **A real server.** be-host's network carries WebSocket messages, and only the block client
  pairs a request with its answer. The block client counts each request to the server as awaited
  until it is answered or the connection is declared lost (by its own timer, so a connection that
  silently stops answering never holds up settle): `Connection::awaited_requests`, which the stack
  reports as busy reasons today and step 2 reports to the executor as open ops of its own.
  Requests started inside `be_block_client::out_of_step` (what reads again what
  the device holds, classified where each read is defined: the outbox's drain, listings,
  revisions, trees, summaries read again) count as out of step, not busy; `synced` stays a question the stack answers. A push
  stays `wait TEXT`.
- **Native work be-host still does itself** until plans/host_as_platform_adapter.md moves it into
  guests: the block stack on the page until its step 6, its own UI until step 16. Their lists stay until
  then. A native service the root calls is covered already: the root's op to it is open.
- **What comes from outside the process:** Wayland and X11 programs, the OS. `pause` before a
  `shot`, as now.

## Rounds

The test host steps guests in rounds:

1. Every instance with a step to run steps, each on its own thread as in production, in parallel.
2. What each sends meanwhile (op calls and answers to other instances, capability requests,
   frames for its spawner) is held, not delivered.
3. Once every step returned, the scheduler delivers what was held in a fixed order (by instance,
   then by the order each sent it), and the completions it chose to deliver this round, in the
   same order.

A step depends only on its instance's state and what it was handed as the step began, so which
thread finished first changes nothing. That holds only while nothing a guest reaches during a step
is shared and changes: what it calls into must be its own (its memory, its directory, its seeded
randomness), fixed for the round (the virtual clock, the staged files), or a request held to the
barrier. Known breaks of that: any id handed out from a counter shared across instances during a
step; GPU submissions on the shared queue, wherever one guest reads what another wrote;
a directory granted to two instances; a cache whose hit or miss a guest can see. Rounds run
steps one at a time or in parallel with the same trace, which is how the rest are found.

Completions never land when they happened to finish. A paced GPU delivers every one at the app's
next poll, waiting for any not finished (`Gpu::pace`, which be-wasm-host sets for an app loaded
under a pacer, and `App::pace` for a root loaded before it); an app's next step comes only from its
spawner, never a GPU wake, so the executor holds no GPU completion. A socket's or request's answer
reaches an instance through its spawner's capabilities: under the test host, from the server in
process, which the rounds poll before their guests step; be-sim's `Echo`, which answers in the
step that asked, serves be-wasm-sandbox-host's test of a granted instance alone.
On a real device (lavapipe), be-wasm-root-host's tests hold both to it: guests that await an
async pipeline and, across their steps, a buffer map report and read back the same frames one at
a time, in parallel and under seeds (be-wasm-guest-paced-gpu, whose pipeline lands at the poll its
future makes as it asks, be-wasm-gpu-guest's); and a root loaded on the device before
`Root::paced` presents, with the triangle it embeds, the same pixels frame by frame either way,
and settles on them under seeds.

The root runs inline on the test's thread, as be-host runs it (be-wasm-root-host's `Core`), between
rounds, until it answers its frame.

## Seeds

- **verify runs one canonical schedule**: every ready instance steps each round, nothing is held
  back, and the merge order is fixed. No randomness, so the schedule follows only from who sent
  what to whom: a change that adds a message moves what depends on that message, not unrelated
  deliveries.
- **`stress --seeds=N` explores** by holding a ready instance back one round or more, as a slow
  thread would. Each decision is a hash of the seed and a stable name for it (the app's id, the
  method or frame, its sequence within that instance), not a draw from one stream, so a change in
  one app leaves the decisions about others as they were.
- **A seed that fails becomes a test that states its holds**, in drive's terms (hold this app's
  calls to that method for N rounds), since a seed does not survive code changes and a hold says
  which race it covers.
- Tests assert on settled outcomes (`paint`, `wait`), which a correct program reaches under any
  schedule. A test that counts frames or steps, as the keystroke test does, changes when a hop is
  added, which is the point of it; keep such tests few.
- **A frame's deadline is a number of rounds.** Natively a host frame waits for its apps' steps
  only until its deadline, and what lands later waits a frame: that is where frame counts vary.
  Under `sim` a root's frame runs rounds until it draws, which it can do before a held release
  lands (it waits on other answers, not that one): the release then reaches the root at the next
  pass, which with the clock running is the next host frame, so holds already cross frames. A
  seed also gives each root frame a deadline in rounds or none (`Schedule::frame_rounds`), past
  which the frame draws with what it has, as a slow thread's answer makes it. A test that counts
  frames keeps its holds within the frame (`Setup::within_frame`, drive's `holds within-frame`):
  no frame then has a deadline in rounds, and what a frame held is released as it ends, stepping
  nothing for it (`Pacer::frame_done`), so with the clock stopped the root is passed again in the
  same host frame for what was released; and once no guest is ready to step, a round releases
  what is held at its barrier, so a frame never runs empty rounds waiting on a hold, in which the
  server would be polled and work the canonical schedule leaves for the next frame would land.
  Seeds then still reorder what lands within each frame, and the frames and root passes a test
  counts hold under every seed (be-sim-host's
  `be_hosts_root_path_takes_drives_holds_within_frame_and_counts_frames_as_it_did`, seeds 1 to 12),
  while other tests see the frame counts a late answer gives. The rounds a frame runs still
  differ: a hold lets one guest's steps overlap another's (62 rounds under seed 1 where the
  canonical schedule runs 65).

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
     └─ be-server on a current-thread tokio runtime with paused time, polled by the scheduler
be-sim-host: builds the seams above (rounds, the server and its dial, the directory, the clock)
```

The host under test is be-host's own root path: `RootShell` (crates/be-host/src/root.rs),
stepped in process by `beui_platform_headless::testing::Stepped`. Drive's command set, settle,
`synced`, the window's tree, input, paint, the lock, the clipboard, file dialogs and the platform
calls are then be-host's and beui-layer-drive's own code, not a copy: an earlier test host
(be-sim-host's `SimHost`) re-implemented them, and every review found its copies drifting.
be-sim-host builds only the seams `RootShell` takes under `sim`: `Rounds` with `Polled`, the
in-memory server (be-host-server's `testing::Server`) and its dial, a temporary directory, the
virtual clock's origin and its pinned wall clock. It keeps the bare-root trace tests (a root,
the stack's instance and a type module in rounds, with no shell).

- **The clock.** Everything reads the virtual clock: the root's frames and their deadlines, the
  WASI clock guests read, timers, the root's own sleeps (one `be_wasm_host::Clock` for the root
  and the instances it grants timers, which `start_root` loads it on), and the server's tokio
  time. Not yet: an app granted no timers (the triangle) has no clock of its own, so the
  monotonic clock WASI reads it is the wall's; WASI's `random_get` reads the system's
  randomness; and under `Run::Parallel` a socket's or fetch's call (`Net::connect`, `fetch`,
  `send`) reaches the polled runtime in the order the guests' threads made it, not the order
  they joined, which several devices (step 12) will meet. A step that runs past `STEP_TIMEOUT`
  is still interrupted on wall time, which only fails the test. V8's own threads (concurrent GC,
  tier-up) change timing, not what a guest computes.
- **The server inside.** Its ready tasks and the bytes in its streams are the scheduler's state
  too, so nothing about it is counted by hand. Built: be-host-server's test `Server` with
  `Transport::Memory` runs be-server over streams in memory (`be_server::listen::memory`) on a
  be-sim `Polled` runtime, current-thread with its time paused, which `Rounds::poll` has each
  round poll until nothing is ready before its guests step, and whose clock only
  `Polled::advance_to` moves. Its server is seeded (`be_server::outside::Outside::seeded`): its
  ids and secrets come from the seed, its time of day from that clock, and its file work runs in
  place on the polling thread. Its `select!`s are `biased;` and the hub and session registry keep
  their clients in ordered maps, so what a client is sent follows from what happened. Devices
  connect through `Server::connect`, a pipe each, which `Server::offline` cuts (every pipe made
  before, even if it comes back at once) and refuses while away.
- **Paintings.** be-host composes a window's painting from display lists the root's surfaces and
  its apps' screens painted (beui-root-painting's `decode` and `compose`), not from pixels read
  back. Under `Stepped` there is no GPU (`display: None`): the layers paint. Tests that need
  `Options::gpu` or a `shot`, and the desktop and Wayland ones, stay on the process path.
- **Built.** be-sim-host's `SimHost::root` starts a staged root (be-host-runtime's `start_root`)
  under `sim` with the seams above, and each `frame` moves the virtual clock, then runs rounds
  until none is left. be-sdk-root-testing's root spawns the stack's instance and adds a local
  account through it; handed the bundle's apps (`Setup::stack_start`), the instance opens the
  session it makes and spawns the workspace app's type module for it; the root, the instance,
  that module and the triangle give the same trace one at a time and in parallel, and the network
  reaches the server alike either way. be-wasm-root-host's tests run under `sim` (its tests'
  `root` and `embedding`), but those about the native frame clock `sim` replaces. The block
  stack's test runs its root as `SimHost` does.

  be-host's root path runs on the same seams (`be_host::testing::root`): `RootShell` under
  `sim` (`root::Sim`) grants the test's `net`, steps its root paced by the rounds, which it runs
  until none is left before each pass rather than waiting on its apps' threads, decides a re-pass
  by what serving sent alone, says UTC, and gives a root a no-op device where the window has no
  renderer. beui's `Stepped` steps it with its clock moved by drive alone
  (`clock_moved_by_drive_alone`, drive's `clock stop`), the guests' clock starting at
  `be_wasm_host::Clock::origin` and the wall clock pinned. be-sdk-root-testing's root (spawning
  the stack, a press, `synced`, `paint`) and be-root reaching its account picker give the same
  tree, painting and trace one at a time and in parallel (be-sim-host's tests).
  Several run in one process at once, a thread each: each in-process be-host is a be-host of its
  own (`be_host_base::shell`, which its thread enters), and what is the whole host's is kept by
  it: its notices, its panic reports, its wakers and unsent saves (`host::forget` lets them go
  with it), and the instances it granted the platform (`platform_grant`); the runtime's palette
  and headless flags are its thread's, as the runtime is; V8's code cache is the process's own
  be-host's alone. Two in-process be-hosts stepped in turn keep their notices apart, and two
  be-hosts' roots naming the same root and handle their shell each hold their own.
  What host tests drive besides goes through the same path, each tested the same one at a time and
  in parallel: the window's clipboard and the file dialogs a root asks for an app it runs are
  beui's headless platform's, which drive answers (`clipboard`, `upload`, `save`); `pause` is the
  only thing that moves the clock; and be-root's stack, given a dev workspace on the test's server
  (`testing::Seams::dev_workspace`, which has the root spawn the stack's instance), goes `offline`
  as the server cuts its connections and comes back in step after `network` (be-sim-host's
  `Seams::connections` counts what it dialed). The test server's `stall`, `hold_new` and `cut`
  act on its connections in memory as on its devices' relays, so a network that silently stops
  carrying anything (`HostTest::unreachable`) is declared lost on the clock drive moves.
  Holds: a paced guest's thread tells its gate which methods its step's frames started, and
  be-sim holds back what that step produced at the barrier, by its guest's name, the method's
  (`package/interface#method`) and the call's number among that guest's calls of it (`Hold`,
  written `GUEST METHOD CALL ROUNDS`). A seeded schedule holds a call a round by a hash of those;
  a test holds one by `Setup::holds` or drive's `hold APP METHOD CALL ROUNDS` (`Program::hold_call`,
  which `RootShell` hands its pacer under `sim`); the holds a seeded run made
  (`Rounds::holds_made`), held on the canonical schedule, give the same run again.
  `stress NAME --seeds N` runs be-sim-host's tests under the seeds 1 to N (`BE_SIM_SEED`), and a
  failing seed's holds are printed as a test holds them. A root's frame under `sim` waits for its compiles before it steps, and a paced guest's
  thread leaves waking its spawner to the pacer's barrier.

## Steps

11. **`HostTest` in process.**
    `HostTest` sends its commands (`driven().request`) to a `Stepped<RootShell>` in process
    rather than over drive's socket, for every host test that needs no GPU, `shot` or desktop.
    Done when: the two tests in plans/backlog.md item 60 pass in process 200 times under `stress`
    load, and those backlog entries go. Touches crates/be-host-tests, be-host.

12. **Several devices.**
    Depends on: step 11.
    `HostTest::device` in process adds a `RootShell`, with its own directory and account, on the
    same scheduler and server, rather than a process: a thread per shell, stepped in lockstep from
    the test's thread (be-sim-host's `two_be_hosts_in_process_…` test does it for two). Left of
    the process's globals: `be_host_blocks::cuts` and `run_as_desktop`, if they survive
    plans/host_as_platform_adapter.md's strip, and the runtime's audio output, which the first
    be-host sets. Two more to check across shells: be-host-base's `watches`, whose
    published values are kept by the host thread's `publishing_scope`, may already be per thread
    but no test runs two shells through them; and a thread a be-host spawns works for the
    process's own be-host (`be_host_base::shell::PROCESS`) unless it enters its host's, so a
    notice a worker reports lands in shell 0, which a second in-process device never shows: work
    that reports carries its be-host's id and enters it. Done when: the host tests that use a second
    device (pairing, sharing, hosted blocks, a connection that drops) run in process, the same
    every run. Touches crates/be-host-tests, be-host, be-host-blocks, be-host-runtime.

13. **Seeds.**
    Depends on: step 11.
    Built for the test host's own tests (Built): holds, drive's `hold APP METHOD CALL ROUNDS`, and
    `stress NAME --seeds N` over be-sim-host's tests. Left: `stress --seeds` over the host tests
    once they run in process (step 11). A frame's deadline in rounds and `within_frame` are
    built (Seeds). Done when: a host test made to fail only if one app's
    answer lands a round late is found by `stress --seeds`, and the holds it printed fail it again
    as a test; and the keystroke test passes under 100 seeds with its holds within the frame and
    shows a different count under some seed without. Touches be-tool-local (`stress`), crates/be-host-tests.

14. **Host tests move to the test host.**
    Depends on: steps 11, 12 and 13; plans/host_as_platform_adapter.md step 8 (no `Reach::Host`).
    Every host test that is not about what the test host leaves out (Why) runs on it; the rest stay
    on be-host. Write guides/testing_a_gui.md's section on choosing between them, rounds, seeds and
    holds. Done when: verify runs no host test on be-host but those. Touches crates/be-host-tests,
    guides.
