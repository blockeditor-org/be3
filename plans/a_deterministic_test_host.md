# A deterministic test host

Depends on: plans/host_as_platform_adapter.md step 4b for running be-root (step 10 here); the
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
- **Completions held:** a compile, a GPU pipeline or map, a socket's or request's answer that has
  arrived and not been delivered.

Not every open op is work: a watch answers when something changes (`be3:stack`'s
`saving(seen)`, `core(seen)`), a parent waits on its child's next frame (`instance.next`), a
socket listens for pushes. Each method of an `#[interface]` says which it is: **awaited**, the
default, counts until answered; **standing** (an attribute on the method, as `#[secret]` is on an
argument) never holds up settle. The kind is in the interface's schema, so the side relaying a
frame looks it up by package and method.

Settled is then: no step to run or running, no awaited op open, no timer due, no completion held,
and a frame asking for no other. drive's rules stay: a guest that keeps waking itself (an
animation) never settles while the clock runs, and does with it stopped.

What stays outside the executor:

- **A real server.** be-host's network carries WebSocket messages, and only the block client
  pairs a request with its answer. The block client counts each request to the server as awaited
  until it is answered or the connection is declared lost (by its own timer, so a connection that
  silently stops answering never holds up settle), and reports it to the executor as an open op of
  its own. Reading a listing again and sending the outbox count as out of step, not busy, as now;
  `synced` stays a question the stack answers. A push stays `wait TEXT`.
- **Native work be-host still does itself** until plans/host_as_platform_adapter.md moves it into
  guests: the block stack until its step 4b, its own UI until step 16. Their lists stay until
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
barrier. Known breaks of that: be-wasm-gpu-host numbers surfaces and presents from two global
atomics (`GENERATIONS`, `PRESENTS`), and any id handed out from a counter shared across instances
during a step; GPU submissions on the shared queue, wherever one guest reads what another wrote;
a directory granted to two instances; a cache whose hit or miss a guest can see. Rounds run
steps one at a time or in parallel with the same trace, which is how the rest are found.

Completions (a compile, a GPU pipeline, a socket's message) are delivered in the round the
scheduler picks, never when they finished: one not finished by then is waited for.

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
  WASI clock guests read, timers, and the server's tokio time. A step that runs past
  `STEP_TIMEOUT` is still interrupted on wall time, which only fails the test. V8's own threads
  (concurrent GC, tier-up) change timing, not what a guest computes.
- **The server inside.** Its ready tasks and the bytes in its streams are the scheduler's state
  too, so nothing about it is counted by hand. tokio's `select!` picks a branch at random unless it
  is `biased;`, its runtime's seed is set only under `tokio_unstable`, and a `HashMap`'s order
  differs between runs: wherever one decides an order a client can see (pushes to several devices),
  the server fixes it.
- **Paintings.** be-host composes a window's painting from display lists the root's surfaces and
  its apps' screens painted (`src/root/painting.rs`, `decode` and `compose`), not from pixels read
  back. That code moves to a crate both hosts use, so a painting is the same under either. The GPU
  stays real (lavapipe on the VMs) for apps that present.
- **The surface tests use.** The test host answers drive's commands (guides/running/drive.md) as
  calls, in process, so `HostTest` keeps its methods and a test moves by changing how it starts.

## Steps

1. **Awaited and standing ops.** be-wasm-interface takes an attribute on a method marking it
   standing, and the interface's schema carries it, so a host relaying a frame finds the kind of
   the op it starts. Mark the watches (the `seen`-taking methods of `be3:stack` and `be3:root`,
   `instance.next`, sockets' events). Done when: a test relays frames
   between two instances and reads which ops are open and which of them are awaited. Touches
   be-wasm-interface, be-wasm-ops, be-wasm-schema, the `*-api` crates.

2. **Settled, from the executor, in be-host.**
   Depends on: step 1.
   be-wasm-guest-host, be-wasm-sandbox-host, be-host-runtime and be-wasm-root-host record what
   Settled, from the executor, lists, and `Program::busy` reports it, each reason naming the
   instance, the op or the timer (a granted instance's sleep once due on the frame clock:
   be-wasm-root-host's `Root::pending_sleeps`). Delete each hand-written reason it covers (be-host-runtime's
   `Runtime::busy`; be-host's `own_busy` but `session_ending`; the stack's while it runs as an
   instance). Done when: the host tests pass, and a test that holds an op open between two of
   be-wasm-root-testing's instances sees the host busy naming it. Touches those crates, be-host,
   guides/running/drive.md (what busy means).

3. **The block client counts its server requests.** be-block-client counts each request it sent
   the server and has had no answer to as awaited, until answered or the connection is declared
   lost, and the stack reports those as its busy reasons, replacing what `Seen::busy_with` lists
   about the server. Done when: a host test against a server held with `--latency` settles once
   the answers came, and one whose connection silently drops settles once it is declared lost.
   Touches be-block-client, be-host-stack.

4. **Rounds.**
   Depends on: step 2.
   A scheduler, in a new crate (`be-sim`), that be-wasm-guest-host's `thread::spawn` steps under:
   each round it orders the step of every instance that has one, holds what they send, and
   delivers it at the barrier as Rounds says, with the completions it picked. It runs a round's
   steps one at a time or in parallel. Done when: be-wasm-root-testing's root and children, and a
   type module, run in rounds with the same trace one at a time and in parallel, across 100 runs
   under load. Touches be-wasm-guest-host, be-wasm-host, be-sim.

5. **Nothing shared that changes during a step.**
   Depends on: step 4.
   Make what guests reach during a step their own, fixed for the round or held (Rounds): ids from
   be-wasm-gpu-host's `GENERATIONS` and `PRESENTS` and any other counter shared across instances,
   per instance or assigned at the barrier; GPU pipeline and map completions delivered by the
   scheduler. Done when: staged apps that draw, a type module and the stack's instance give the
   same trace one at a time and in parallel. Touches be-wasm-gpu-host, be-wasm-host,
   be-wasm-sandbox-host.

6. **The root under rounds.**
   Depends on: step 4.
   be-wasm-root-host gains `sim` beside `native` and `web`: `Root::frame` runs rounds until the
   root answers or nothing is left, answers `deadline` at the frame's virtual deadline, and fails
   with what the root still waits on (its open ops, its children's frames) when nothing can answer
   it. Done when: be-wasm-root-host's tests run under `sim` with the same frames under several
   seeds. Touches be-wasm-root-host, be-wasm-sandbox-host.

7. **Capabilities on the scheduler.**
   Depends on: step 4.
   Timers fire from the scheduler's clock, files are a temporary directory per root, and `net` is
   a `be_wasm_capabilities_api::host::Net` whose sockets and fetches are in-memory streams to step
   8's server, each answer a completion the scheduler delivers. Done when: a test with
   be-wasm-capabilities-testing sleeps on the virtual clock, which only advancing wakes, and opens
   a socket that echoes through an in-memory peer. Touches be-wasm-host, be-sim.

8. **be-server in process.**
   Depends on: step 4.
   be-server's accept loop (`serve_with_mail`) takes connections from a source the caller gives: a
   TCP listener as today, or in-memory streams (`tokio::io::duplex`) with no peer address. The test
   host runs it on a current-thread tokio runtime with paused time, which the scheduler polls until
   nothing is ready and whose clock it moves with its own. The store's `spawn_blocking` calls
   (SQLite, `store.rs`) run inline under it. Fix the orders a client can see (The test host, The
   server inside). Done when: a test signs in and syncs a block over in-memory streams with no
   thread but the test's, and two runs send the client the same bytes. Touches be-server,
   be-host-server (its `testing` server takes either source), be-sim.

9. **The test host.**
   Depends on: steps 5, 6, 7 and 8.
   A crate (`be-host-sim`) that stages apps as be-host does, runs a root under `sim` with step 7's
   capabilities and step 8's server, composes its paintings with the code moved out of be-host's
   `src/root/painting.rs` into a crate both use, and answers drive's commands (the tree, input by
   target, `settle`, `synced`, `offline`, `pause`, `paint`, `frames`, `hold`) as calls. Done when:
   be-sdk-root-testing's root runs in it, spawns the stack's instance and adds a local account
   through it, as be-host-tests' `a_root_in_place_of_the_hosts_ui_spawns_the_block_stack_and_adds_an_account_through_it`
   does in be-host. Touches be-host,
   the new crates, be-sdk-root-testing.

10. **be-root under the test host.**
    Depends on: step 9; plans/host_as_platform_adapter.md step 4b.
    The test host answers what be-root asks of `be3:root`, as be-host does natively without a
    block stack of its own: fonts, statistics, the lock, the clipboard, `open-page`, the settings
    it applies. `HostTest` starts either host, and crates/be-host-tests gains a group that runs on
    the test host. Done when: the two tests in plans/backlog.md item 60 pass on the test host 200
    times under `stress` load, and those backlog entries go. Touches crates/be-host-tests,
    be-host-sim.

11. **Several devices.**
    Depends on: step 10.
    `HostTest::device` on the test host adds a root, with its own directory and account, on the
    same scheduler and server, rather than a process. Done when: the host tests that use a second
    device (pairing, sharing, hosted blocks, a connection that drops) run on the test host, the
    same every run. Touches crates/be-host-tests, be-host-sim.

12. **Seeds.**
    Depends on: step 10.
    `stress --seeds=N` runs a test on the test host under N seeds, each holding instances back by
    rounds as Seeds says, and a failure prints the holds that made it, in the form a test writes
    them (a `hold` that names an app, a method and a number of rounds, which drive and the test
    host both take). verify runs the canonical schedule. Done when: a test made to fail only if one
    app's answer lands a round late is found by `stress --seeds`, and the holds it printed fail it
    again as a test. Touches be-tool-local (`stress`), beui-layer-drive, be-host-sim,
    crates/be-host-tests.

13. **Host tests move to the test host.**
    Depends on: steps 10, 11 and 12; plans/host_as_platform_adapter.md step 8 (no `Reach::Host`).
    Every host test that is not about what the test host leaves out (Why) runs on it; the rest stay
    on be-host. Write guides/testing_a_gui.md's section on choosing between them, rounds, seeds and
    holds. Done when: verify runs no host test on be-host but those. Touches crates/be-host-tests,
    guides.
