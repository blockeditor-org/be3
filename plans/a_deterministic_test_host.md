# A deterministic test host

Depends on: plans/host_as_platform_adapter.md step 4 for running be-root (step 10 here); the
steps before that need nothing from it.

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
  guests: the block stack until its step 4, its own UI until step 16. Their lists stay until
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

## The test host

```
test (Rust, in process)
 └─ the test host: the scheduler, the virtual clock, drive's commands as calls
     ├─ root (be-root), stepped inline between rounds          be-wasm-root-host, `sim`
     │   ├─ the block stack's instance ─ type modules          a thread each, in rounds
     │   └─ the shell and apps                                 a thread each, in rounds
     ├─ capabilities: timers on the virtual clock, files in a temporary directory per root,
     │   `net` to the server below over in-memory streams
     └─ be-server on a current-thread tokio runtime with paused time, polled by the scheduler
```

- **The clock.** Everything reads the virtual clock: the root's frames and their deadlines, the
  WASI clock guests read, timers, and the server's tokio time. Not yet: an app granted no timers
  (the root, an app such as the triangle) has no clock of its own, so the monotonic clock WASI
  reads it is the wall's; WASI's `random_get` reads the system's randomness, and its `REALTIME`
  the system's time for an app granted no timers (the test host pins the wall clock of the
  instances granted them to its virtual one, `Root::pin_wall_clock`); and under `Run::Parallel`
  a socket's or fetch's call (`Net::connect`, `fetch`, `send`) reaches the polled runtime in the
  order the guests' threads made it, not the order they joined, which several devices (step 11)
  will meet. A step that runs past
  `STEP_TIMEOUT` is still interrupted on wall time, which only fails the test. V8's own threads
  (concurrent GC, tier-up) change timing, not what a guest computes.
- **The server inside.** Its ready tasks and the bytes in its streams are the scheduler's state
  too, so nothing about it is counted by hand. Built: be-host-server's test `Server` with
  `Transport::Memory` runs be-server over streams in memory (`be_server::listen::memory`) on a
  be-sim `Polled` runtime, current-thread with its time paused, which `Rounds::poll` has each
  round poll until nothing is ready before its guests step, and whose clock only
  `Polled::advance_to` moves. Its server is seeded (`be_server::outside::Outside::seeded`): its
  ids and secrets come from the seed, its time of day from that clock, and its file work runs in
  place on the polling thread. Its `select!`s are `biased;` and the hub and session registry keep
  their clients in ordered maps, so what a client is sent follows from what happened. Devices
  dial it through `Server::connect`, which `Server::offline` cuts.
- **Paintings.** be-host composes a window's painting from display lists the root's surfaces and
  its apps' screens painted (beui-root-painting's `decode` and `compose`), not from pixels read
  back: a crate both hosts use, so a painting is the same under either. The GPU
  stays real (lavapipe on the VMs) for apps that present.
- **The surface tests use.** The test host answers drive's commands (guides/running/drive.md) as
  calls, in process, so `HostTest` keeps its methods and a test moves by changing how it starts.
- **Built.** be-sim-host's `SimHost::root` starts a staged root as be-host starts one
  (be-host-runtime's `start_root`: the bundle `BE_BUNDLE` names, its fonts, the type modules and
  the platform's grants the test gives) under `sim`, granting timers on the held clock, a
  temporary directory of its own and `net` as streams in memory to the server in process
  (be-block-client's `net::Native::dialing` `Server::connect`). Each `frame` moves the virtual
  clock (the root's frame time, the held clock from `be_wasm_host::Clock::origin`, and
  `Polled::advance_to`), then runs rounds until none is left, as natively instances run between
  frames: under `sim` a root's frame runs rounds only while the root itself waits.

## Steps

9. **The test host.**
   be-sim-host as Built says runs be-sdk-root-testing's root, which spawns the stack's instance
   and adds a local account through it; the root, the instance and the triangle give the same
   trace one at a time and in parallel, and the network reaches the server alike either way. It
   answers drive's commands as calls (`tree`, `place`, `click`, `key`, `type_text`, `wait`,
   `settle`, `synced`, `offline`, `pause`, `frames`, `paint` with beui-root-painting), the same
   tree and painting either way; `hold` comes with Seeds (step 12).
   Left:
   - A type module in that trace. The test root hands the instance no apps
     (`StartConfig::apps`), so it knows no type module: it hands it a staged app's manifest whose
     type is a module (the counter's) and makes a block of that type through it.
   - be-wasm-root-host's tests under `sim`, but those about wall time itself (a frame past its
     deadline, `a_frame_past_its_deadline_draws_without_the_child_it_waits_for`; a root past its
     patience, `a_root_that_keeps_waking_itself_without_answering_stops_at_its_patience`), which
     test the native frame clock `sim` replaces; today one module runs under it
     (`the_root_and_its_child_run_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel`),
     the rest native.
   Done when: the stack's instance and a type module it spawns give the same trace one at a
   time and in parallel (their spawner, the stack, then steps between rounds, so
   be-block-type-host's type-module test can compare the whole trace, not only what it comes
   to); and be-wasm-root-host's tests run under `sim` but those two. Touches be-sim-host,
   be-sdk-root-testing, be-wasm-root-host.

10. **be-root under the test host.**
    Depends on: plans/host_as_platform_adapter.md step 4 (the stack's instance serving the
    root's editors as be-host does).
    Built: be-sim-host stages be-root and always hands the root a `StartConfig` (the staged apps
    and the build, `be_host_stack::types::staged_for_instance`), as be-host does behind
    `STACK_INSTANCE`: the test host has no block stack of its own. The root guest runs on the
    clock the instances it grants timers share (be-host-runtime's `start_root` loads it with
    `Host::with_clock`, which `Root::start` hands its sandbox), so its own sleeps follow the
    host's frame clock under both hosts. The test host's clock is a stopped one, as `HostTest`
    stops be-host's: `frame(moves)` moves it only for `pause`, and `synced` moves it to the
    soonest pending sleep (the root's and its instances'). `settle` counts what the root's apps
    have in flight (`Root::apps_unsettled`: a compile, frames waiting) and waits for a compile on
    the root's wake rather than racing it. be-root reaches its account picker in one `settle`,
    the same every run.

    10b. **The test host answers what be-root asks of its host.**
    Under be-host, `src/root/serving.rs` and `src/root/platform.rs` answer the root's calls of
    `be3:root` and the apps' calls it relays (fonts, which be-host-runtime's `root_fonts` now
    serves both; statistics, the lock, the clipboard, `open-page`, the settings it applies,
    thumbnails, files, editors, names, finds, shells, panels and docks, displays, secrets). Move
    the parts that need no beui window out of be-host into be-host-runtime (or a be-host-* crate of
    their own) and call them from both hosts, as `start_root` is shared, rather than copying them
    into be-sim-host. First, from the review of the calls step 9 built:
    - One definition of settled, in be-wasm-root-host beside `StackInStep`, that both hosts read:
      be-sim-host's `settle` counts `Root::apps_unsettled` and the stack's busy reasons, and
      leaves out `Root::awaited`, which lists the root's calls of its host and the apps' it
      relays, unanswered while the test host does not serve them; with them served, the awaited
      ops count, as be-host's `busy` counts them.
    - Input through beui-layer-drive's `Gestures`, as drive builds it, rather than events
      written by hand (`SimHost::key`, `click`).
    - `wait` reading what drive's `waited` reads.
    - Tests of `offline` and `synced` that a local account does not make trivial: a device on
      the server in process, cut and brought back, and one coming in step after a type
      module's quiet spell.
    Done when: be-root adds a local account and opens a text in the test host, every call it
    makes of its host answered by code be-host runs too. Touches be-host, be-host-runtime,
    be-sim-host, be-wasm-root-host.

    10c. **`HostTest` starts either host.**
    Depends on: 10b.
    `HostTest` (crates/be-host-tests) starts be-host or the test host, its methods and `run`'s
    words mapped onto `SimHost`'s calls in process, and crates/be-host-tests gains a group that
    runs on the test host. Done when: the two tests in plans/backlog.md item 60 that this step
    names (`a_keystroke_into_a_text_settles_in_five_frames_or_fewer`, which counts frames, and
    `be_root_in_place_of_the_hosts_ui_creates_an_agent_in_a_personal_organization`) pass on the
    test host 200 times under `stress` load, and those backlog entries go. Touches
    crates/be-host-tests, be-sim-host.

11. **Several devices.**
    Depends on: step 10c.
    `HostTest::device` on the test host adds a root, with its own directory and account, on the
    same scheduler and server, rather than a process. Done when: the host tests that use a second
    device (pairing, sharing, hosted blocks, a connection that drops) run on the test host, the
    same every run. Touches crates/be-host-tests, be-sim-host.

12. **Seeds.**
    Depends on: step 10c.
    `stress --seeds=N` runs a test on the test host under N seeds, each holding instances back by
    rounds as Seeds says, and a failure prints the holds that made it, in the form a test writes
    them (a `hold` that names an app, a method and a number of rounds, which drive and the test
    host both take). verify runs the canonical schedule. Done when: a test made to fail only if one
    app's answer lands a round late is found by `stress --seeds`, and the holds it printed fail it
    again as a test. Touches be-tool-local (`stress`), beui-layer-drive, be-sim-host,
    crates/be-host-tests.

13. **Host tests move to the test host.**
    Depends on: steps 10c, 11 and 12; plans/host_as_platform_adapter.md step 8 (no `Reach::Host`).
    Every host test that is not about what the test host leaves out (Why) runs on it; the rest stay
    on be-host. Write guides/testing_a_gui.md's section on choosing between them, rounds, seeds and
    holds. Done when: verify runs no host test on be-host but those. Touches crates/be-host-tests,
    guides.

14. **A paced app on a real device.**
    A test on lavapipe in which an app, stepped in rounds, awaits an async pipeline and a buffer map
    across its steps, and whose trace and presented frames are the same one at a time and in
    parallel and over a few seeds; and a root loaded before `Root::paced` (as be-host loads it)
    whose own GPU is paced on that device. Done when: it passes 40 runs. Touches be-wasm-host or
    be-wasm-root-host's tests, be-sim.
