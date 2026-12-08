# A deterministic test host

Depends on: plans/host_as_platform_adapter.md step 4b for running be-root (step 7 here); the
steps before that need nothing from it.

A host for tests that runs be-root, the block stack's instance, type modules and apps (the same
wasm the product runs) on one thread, under one scheduler and a virtual clock, with be-server in
the same process over in-memory connections. What runs next is the scheduler's choice alone,
taken from a seed, so a test does the same thing every run however loaded the machine is, and a
failure names its seed and repeats with it.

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
  does that runs concurrently reaches the host through four interfaces: `be3:sandbox` (spawning and
  stepping instances), `be3:capabilities` (network, timers, files), `be3:gpu` and `be3:root`. Every
  guest is single-threaded and stepped (decisions/guests_are_single_threaded.md), so a host that
  serves those four interfaces from one thread decides every interleaving, and nothing in the
  client changes for it.
- Settled becomes a fact the scheduler holds rather than a list: no instance has a step to run, no
  timer is due on the virtual clock, and the server has nothing to do. A root waiting on something
  nothing can answer fails at once, naming what it waits on, rather than timing out.
- Several devices are several roots on one scheduler and one server, rather than processes.

What it does not test, which a smaller set of host tests on be-host keeps testing: the platform
adapters (winit, DRM, the web page, Android), input normalization, compositing into real windows,
program windows (Wayland, X11, Windows), the capabilities be-host serves (its `net`, its timers),
real threads racing, and the web, where each instance is a web worker.

## The shape

```
test (Rust, in process)
 └─ the test host: the scheduler, the virtual clock, drive's commands as calls
     ├─ root (be-root), stepped inline as be-host steps it         be-wasm-root-host, `sim`
     │   ├─ the block stack's instance ─ type modules              inline instances
     │   └─ the shell and apps                                     inline instances
     ├─ capabilities: timers on the virtual clock, files in a temporary directory,
     │   `net` to the server below over in-memory streams
     └─ be-server on a current-thread tokio runtime with paused time, polled by the scheduler
```

- **Instances.** be-wasm-guest-host's `thread::spawn` runs each guest's `Runnable` on a thread of
  its own, fed by an `Order` channel (`Spawner`, `Host`, `Stop`) and reporting `Event`s. The test
  host keeps the `Runnable` on its own thread and calls `start` and `step` itself when the scheduler
  picks it, reporting the same events, so the spawner (be-wasm-sandbox-host, be-host-runtime's
  backends, be-sdk-root) cannot tell the difference. A capability answer (`HostSteps::step`) and a
  wake queue a step instead of ringing a thread.
- **The root.** be-wasm-root-host steps the root with `Core` on every platform and differs only in
  how it waits between steps (`native` waits on a bell up to the frame's deadline, `web` steps in
  slices). `sim` never waits: it runs whatever the scheduler holds until the root answers its
  frame, and the frame's deadline is a time on the virtual clock.
- **The scheduler.** A queue of instances with a step to run, timers on the virtual clock, and the
  server's runtime. It picks the next step from the queue by a seeded random order, advances the
  clock only when the test asks (as `drive pause` does with the clock stopped), and reports
  settled as above. Under seed 0 it runs the queue in order.
- **The clock.** Everything reads the virtual clock: the root's frames, the WASI clock guests read,
  timers, and the server's tokio time. A step that runs past `STEP_TIMEOUT` is still interrupted on
  wall time, which only fails the test.
- **Paintings.** be-host composes a window's painting from what the root's surfaces and its apps'
  screens painted (`src/root/painting.rs`, `decode` and `compose`): display lists, not pixels read
  back from the GPU. That code moves to a crate both hosts use, so a painting is the same under
  either. The GPU stays real (lavapipe on the VMs) for apps that present.
- **The surface tests use.** The test host answers drive's commands (guides/running/drive.md) as
  calls, in process, so `HostTest` keeps its methods and a test moves by changing how it starts.
  `settle`, `synced` and `paint` mean what they mean under `step on`, with the scheduler's settled
  in place of `Program::busy`.

## Steps

1. **Several isolates on one thread.** be-wasm-host gives each instance its own
   `v8::SharedIsolate`, locked by the thread that runs it, sets the stack limit from that thread's
   stack (`engine::limit_stack`), and relies on the trap handler for memories that stay put. Find
   what breaks when one thread steps several instances in turn, locking and entering each isolate
   per step, and fix it in be-wasm-host. Done when: a native test steps two staged apps and a type
   module, interleaved step by step, on one thread through their `Runnable`s, and a test that
   steps them on threads of their own still passes. Touches be-wasm-host, be-wasm-guest-host.

2. **Instances without a thread, and the scheduler.**
   Depends on: step 1.
   be-wasm-guest-host gains a way to run a `Runnable` inline that answers to the spawner as
   `Threaded` does (its events, `HostSteps`, wakes, stopping), and a scheduler, in a new crate
   (`be-sim`), that holds which inline instances have a step to run and the timers on a virtual
   clock, picks the next step by a seed, and says whether anything is left. Done when: a test runs
   the echo guest and a type module inline under the scheduler and sees the same events under
   every seed it tries, in the order that seed gives. Touches be-wasm-guest-host, be-wasm-host,
   be-sim.

3. **The root under the scheduler.**
   Depends on: step 2.
   be-wasm-root-host gains `sim` beside `native` and `web`: `Root::frame` runs the scheduler until
   the root answers or the queue is empty, answers `deadline` at the frame's virtual deadline, and
   fails with what the root still waits on (its open ops, its children's frames) when nothing can
   answer it. be-wasm-sandbox-host spawns inline instances under it. Done when: be-wasm-root-host's
   tests run under `sim` with be-wasm-root-testing's root (its echo and painting children), with
   the same frames under several seeds. Touches be-wasm-root-host, be-wasm-sandbox-host.

4. **Capabilities on the scheduler.**
   Depends on: step 2; plans/host_as_platform_adapter.md step 2 (granted timers on the frame
   clock).
   be-wasm-host's capabilities read time and fire `timers.sleep-until` from the scheduler's clock,
   files are a temporary directory per root, and `net` is a `be_wasm_capabilities_api::host::Net`
   whose sockets and fetches are in-memory streams to step 5's server, each answer queued on the
   scheduler rather than called from another thread. Done when: a test with
   be-wasm-capabilities-testing sleeps on the virtual clock, which only advancing wakes, and opens
   a socket that echoes through an in-memory peer. Touches be-wasm-host, be-sim.

5. **be-server in process.**
   Depends on: step 2.
   be-server's accept loop (`serve_with_mail`) takes connections from a source the caller gives:
   a TCP listener as today, or in-memory streams (`tokio::io::duplex`) that know no peer address.
   The test host runs it on a current-thread tokio runtime with paused time, which the scheduler
   polls until nothing is ready and whose clock it moves with its own. The store's
   `spawn_blocking` calls (SQLite, in `store.rs`) run inline under it, since a blocking pool's
   threads would race. Done when: a be-server test signs in and syncs a block over in-memory
   streams on paused time, under the scheduler, with no thread but the test's. Touches be-server,
   be-host-server (its `testing` server takes either source), be-sim.

6. **The test host.**
   Depends on: steps 3, 4 and 5.
   A crate (`be-host-sim`) that stages apps as be-host does, runs a root under `sim` with step 4's
   capabilities and step 5's server, composes its paintings with the code moved out of be-host's
   `src/root/painting.rs` into a crate both use, and answers drive's commands (the tree, input by
   target, `settle`, `synced`, `offline`, `pause`, `paint`, `frames`) as calls. Done when:
   be-sdk-root-testing's root runs in it, spawns the stack's instance and adds a local account
   through it, as plans/host_as_platform_adapter.md step 3's test does in be-host, with the same
   painting under several seeds. Touches be-host, the new crates, be-sdk-root-testing.

7. **be-root under the test host.**
   Depends on: step 6; plans/host_as_platform_adapter.md step 4b.
   The test host answers what be-root asks of `be3:root`, as be-host does natively without a block
   stack of its own: fonts, statistics, the lock, the clipboard, `open-page`, settings it applies.
   `HostTest` starts either host, and crates/be-host-tests gains a `sim` group that runs on it.
   Done when: the two tests in plans/backlog.md item 60 pass on the test host under 200 seeds and
   under 200 stressed runs (`stress`), and those backlog entries go. Touches crates/be-host-tests,
   be-host-sim.

8. **Several devices.**
   Depends on: step 7.
   `HostTest::device` on the test host adds a root, with its own directory and account, on the same
   scheduler and server, rather than a process. Done when: the host tests that use a second device
   (pairing, sharing, hosted blocks, a connection that drops) run on the test host, each the same
   under several seeds. Touches crates/be-host-tests, be-host-sim.

9. **Seeds in verify and stress.**
   Depends on: step 7.
   verify runs each test on the test host under one fixed seed, and a failure prints its seed and
   how to run it again under that seed alone. `stress` gains `--seeds=N`, running a test under N
   seeds rather than under load. Done when: a test made to fail only under some orders is found by
   `stress --seeds` and fails again under the seed it printed. Touches be-tool-local (`stress`),
   crates/be-host-tests.

10. **Host tests move to the test host.**
    Depends on: steps 7, 8 and 9; plans/host_as_platform_adapter.md step 8 (no `Reach::Host`).
    Every host test that is not about the platform adapter (the list under Why above) runs on the
    test host; the rest stay on be-host. Write guides/testing_a_gui.md's section on choosing
    between them, and what settled means under the test host; guides/running/drive.md keeps
    `Program::busy` for driving be-host, which agents still do. Done when: verify runs no host test
    on be-host but the adapter's, and no test on the test host reads `Program::busy`. Touches
    crates/be-host-tests, guides.
