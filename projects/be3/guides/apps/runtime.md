# How the host runs apps

## Discovery and staging

The build stages every `be-app-*` crate beside be-host: its module built for
`wasm32-wasip1`, single-threaded (projects/be3/decisions/guests_are_single_threaded.md), with the app profile (apps link wgpu with only its `custom`
backend, and a pure guest links no wgpu), its manifest as
`<app id>.app.json`, its type module, its worker modules under
`workers/<app id>/` (projects/be3/guides/adding_an_app.md, Workers) and the shared libraries
(projects/be3/guides/app_libraries.md), only as `.wasm`: the host compiles each module as
it loads. `apps.json` lists the manifests.
They sit beside the executable natively, in the APK's assets on Android and
at the bundle root in the browser; native and Android share one loader
(`editors/app/discovery/bundle.rs`).

## Backends

`be-host-runtime/src/runtime.rs` owns the runtimes `be` runs natively, their
instances, input, errors and restarts, over a `Backend` (`wasm.rs`, V8): a
`be_wasm_guest_host::Channel` under a `Worker`, which queues frames, steps the guest when it is ready and finds a
hung step. Neither side polls: everything an app says wakes the host, in
order, and the reverse.

`wasm.rs` runs the guest through `projects/be3/crates/be-wasm-host`, which embeds V8 (the
rusty_v8 `v8` crate) and runs every wasm guest outside the browser: apps,
type modules and the wasm app tests. V8 compiles a module when
it loads (Liftoff, then TurboFan on hot code); each module's bytes are
compiled once per process and shared between isolates as a
`v8::CompiledWasmModule`. Libraries are trimmed as they load to the exports
the staged apps import (`keep_exports`), since V8 wraps every export of an
instance. What TurboFan optimised is kept in a code cache
(`be-wasm-host/src/cache.rs`) under the data directory's `code-cache/`; tests
run on Liftoff alone (`BE3_V8_FLAGS`, below) and read none. Each guest is
single-threaded (projects/be3/decisions/guests_are_single_threaded.md) and has an isolate of
its own (a `v8::SharedIsolate`, locked by the thread that runs it):

- **Imports.** The gpu and transport imports are generated from
  `gpu_local_imports!` and `transport_functions!` as V8 fast-API calls,
  reached from wasm code with no JavaScript between
  (`--wasm-unsafe-fast-api-wrapper`). A fast call may not ask V8 where the
  memory is, so it reads the memory's backing store, which stays where it was
  made: be-wasm-host turns on V8's trap handler, under which a wasm32 memory
  is reserved in full with guard regions and only ever grows in place
  (`engine::memories_stay_put`). That costs about 10 GiB of address space
  per memory, every guest's and worker's, so be-wasm-host turns it on only in
  a process that can reserve 4 TiB (`ROOM`), which it tries once as V8
  starts (`has_room`): not under an arm64 Linux vendor kernel built with
  39-bit addresses (512 GiB), as the PineNote's may be. Where the trap
  handler is off, the imports are ordinary V8 calls that ask where the
  memory is each time, about 200 ns more a call. A process that runs out of
  address space later fails only the guest whose memory could not be
  reserved, which does not start, with V8's allocation error.
- **WASI.** Preview1 is implemented in Rust (`src/wasi.rs`). An app gets no
  files, arguments or environment, as `wasi.js` gives it in the browser; the
  test harness also gets arguments, environment, stdout and its preopened
  directories.
- **Linking.** The be-wasm-dylink `Plan` is carried out over the JavaScript
  WebAssembly API, called from Rust, as `projects/be3/crates/be-host/web/dylink.js` does
  in the browser.
- **Pure guests.** A type module is validated without threads, shared memory,
  relaxed SIMD, garbage-collected types or a second memory, and its memory's
  maximum is capped (`MEMORY_LIMIT`). Of WASI it gets only be-wasm-pure-wasi's
  answers (`wasi::define_pure`; projects/be3/guides/app_libraries.md, Pure guests), and the
  page's `compile` (be-wasm-sandbox-host's web.rs) refuses any other import. The app host has no fuel and no
  canonical NaNs.
- **The sandbox.** `be_wasm_host::sandbox` is the native half of the sandbox
  API (projects/be3/plans/host_as_platform_adapter.md). `spawn` starts an `Instance` of a
  `Source`, on a thread and isolate of its own, with a memory capped at its
  `Config::memory_limit`; an `Instance` is a `Worker` over that thread's
  channel, and dropping it terminates its isolate. A source is either
  - a module from bytes: `compile` checks a pure guest's module and compiles
    it on a thread of its own, once per process for the same bytes (by
    SHA-256, held while anything holds the `Module`, never in the code cache),
    with the memory it defines turned into an import
    (`be_wasm_dylink::importing_memory`), so each instance gets a memory of its own
    size; or
  - a staged app's module (`Staged`): the app's entry point or one of its
    workers, and an `Open` that reads it and its libraries, loaded as the host
    loads that app, with WASI and, unless its `Config::display` gives it the host's device, no
    display (its gpu calls fail). An instance with a display keeps what each of its surfaces
    presented last (`Instance::surface`) until the app lets that surface go, which the gpu host
    reports with what it presented (`Produced::released`). A be-sdk app lets go of each screen
    surface its new layout drops (`Surfaces::place`); another guest, only of those it drops
    itself. An app run as `Presenting` reports what it presented
    each step (`PresentedTexture`), for an instance as for be-host-runtime's apps. A type module
    runs as a plain `App`, which presents nothing.
    be-host's `staged_app(app id, module)` (`src/root/start.rs`) is the one place that
    maps a module's name to a file for a root: the manifest's `entry_point`, or one
    of its `workers` under `workers/<app id>/` (be-host-stack's
    `discovery::worker_file`); any other name is refused. be-host-runtime's own app
    starts load through `Staged` too (`discovery::staged_module`).

  `projects/be3/crates/be-wasm-sandbox-host` serves it to a guest as `be3:sandbox`
  (`projects/be3/crates/be-wasm-sandbox-api`), whose `instance` constructor takes a
  `source`, `module(module-id)` or `app({app, module})`. Its `Server` is given
  a `Loader` for staged modules, which the host plugs in (`staged_app`), since
  finding staged apps lies above be-wasm. be-host-runtime serves every app one
  (`Wire::with_sandbox`, polled with the app's frames in `Backend::receive`,
  dropped when the app stops or fails): `Server::for_app` asks the loader
  (`staged_worker`, which answers only workers, never the entry point) only for
  the app's own id, which an empty `app` names, compiles pure guests' modules
  from bytes, which talk to the app in whatever protocol the two agree on, caps
  each instance's memory at `WORKER_MEMORY_LIMIT` and runs at most `WORKERS` at
  once, workers, modules and compiles under way together, so an app spawns only
  its own workers and modules it compiled (projects/be3/guides/adding_an_app.md, Workers).
  What it compiled is not bounded: it stays until the app stops, as all plugins
  are trusted for now. A worker gets no gpu: a
  worker computes and sends its result back as bytes, which the app uploads
  itself, so no device is handed to it, and on the web, where each worker
  would need a device of its own, it needs none. `projects/be3/crates/be-wasm-root-host`
  serves the root guest one with `Server::new`, which may spawn any staged app
  and compile modules, and `with_display`, so the staged apps it spawns draw on
  the host's device: the root names what one presented in its layer list as
  `Surface::Screen { instance, surface }`, `instance` being the op of its
  `instance` resource, and `Root::surface` answers the texture for it, which
  never leaves the GPU. The root's `Server` may also grant a staged app's
  instance capabilities (`grant`s in its `config`),
  which the host lets it give with `Server::set_capabilities`, and be-wasm-root-host's `Root::with_capabilities` for the root (natively be-host lets its root grant the network, timers, sound on the device's output, the staged apps' type modules and directories under `granted` in its data directory, `src/root/start.rs`); an app's server refuses
  every grant (`APPS_GRANT_NOTHING`) and a module from bytes is granted nothing
  (`MODULES_ARE_GRANTED_NOTHING`). `files(name)` preopens a directory kept under the
  host's (made if need be) as `/data` (`Host::with_files`); `net`, `timers` and `audio` are
  `be3:capabilities` (`projects/be3/crates/be-wasm-capabilities-api`), answered on the instance's own
  thread by be-wasm-host's `capabilities::Capable`, which wraps the guest the thread runs:
  of what the guest sends, frames starting a capability call, and the cancels and
  credits of those ops, go to a host connection of its own, the rest on to the spawner, so
  the spawner never sees them. It tells them apart by the frame's kind, op and method alone
  (`Peeked`), never decoding the arguments of what goes on. A call started under an op the
  spawner started (an editor's call under its editor's op) is taken with no parent, since
  the host's connection never saw that op; only a socket's own calls keep theirs, the
  socket they name, and the cancel of a call started in the same step, which is taken with
  it and answered without a step of its own. Answers arrive from other threads (a socket's, a request's,
  the clock's thread firing sleeps)
  into its inbox, which asks the thread for one step of its own however many arrive before
  it runs (`HostSteps`); such a step
  reaches the spawner's `Worker` as `Event::Ran`, which counts as no step in flight. An instance granted
  anything has every capability call answered so; a call to a capability not granted is refused (`OpError::Denied`, and a socket that says
  `NOT_GRANTED` when asked whether it opened). A socket that did not open has ended so,
  which a waiting `next` hears. The network itself is a `Net` the host
  plugs in (`be_wasm_capabilities_api::host`): natively be-lib-net's `Native`,
  over the same WebSockets and requests as its own connections, to any URL and with the
  headers the guest gives, the host's gateway credential in place of any it sent
  (projects/be3/decisions/plugins_are_trusted_for_now.md). A request dropped while it waits is
  cancelled (`Net::fetch` hands back what cancels it), and one no answer came to fails after
  `net::FETCH_TIMEOUT`. What waits on a socket is bounded: a send past `MAX_WAITING_SENDS` of
  what it has not handed on is refused, and a socket that hears past `MAX_WAITING_HEARD` its
  instance did not take ends, failed. Beside its own, `Capable` serves the
  interfaces an instance was granted (`capabilities::Interface`): `grant.sandbox` is a
  `Server::for_type_modules` per instance, which spawns only type modules and grants nothing
  (`TYPE_MODULES_ONLY`). As each step ends it writes what they are doing for the spawner's
  thread: `Instance::unsettled` holds while one has work left (a type module mid-step), and
  `Instance::granted_holds` counts what they hold. A spawner that counts an instance's work
  as its own waits on `instance.settled`, answered once the instance has nothing left to do.
  `timers` sleep on the server's `Clock` (be-wasm-host's `clock.rs`), the host's frame clock,
  which the instance's WASI monotonic clock reads too: it follows the monotonic clock until the
  host holds it (`Server::hold_clock`, be-wasm-root-host's `Root::hold_clock`), as be-host does
  each frame while drive's clock is stopped, so a sleep fires only as the frame clock reaches it
  (`Clock::hold` fires those it reached before it returns), and the host reads when each pending
  sleep falls due (`Server::pending_sleeps`). On the web the page posts where it holds the clock
  to each instance's worker (a `clock` message), whose `wasi.js` and shim follow it,
  best-effort.
  `Capable` answers through be-wasm-capabilities-host's `Serving`, which the web shares: there
  a granted staged app's worker answers its own calls
  (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
  be-wasm-capabilities-shim, which the `program` rule binds beside every bundle with a
  `bindgen` list, routes the frames `guest.js` hands it, with `setTimeout` as its timers, and
  asks `guest.js` for the steps that deliver what it answered, which the worker reports as
  `ran`. Its network is the browser's WebSockets and `fetch`: a socket's handshake carries no
  header the guest gives, the headers the browser sets itself are dropped from a request, one it
  refuses fails it as `invalid`, and `cookies` sends the page's for the URL's origin. A web host
  lets its root grant the network with `Capabilities::net`. Files granted on the web are a
  directory of the origin private file system (`Capabilities::files` names where they are
  kept), which a files.js worker started beside the instance answers as its `/data`. The web
  grants staged apps everything but a platform extension, which it offers none of yet. An extension
  a host offers nothing of is granted as nothing, natively too (be-host-grants'
  `platform_grant::grant`): the app runs without it, its calls of it refused as not offered. A guest granted
  the sandbox is served it where its capabilities are, on the web in its worker, which spawns its
  children as nested workers (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
  be-host's page lets its root grant the network, timers, the staged apps' type modules and a
  directory each under `/be-host/granted` (be-host-runtime's `staged_type_modules`). The block stack's instance
  (`projects/be3/crates/be-host-stack-instance`, be-host-stack's `instance`) is such a guest: granted
  `/data`, timers and the sandbox, it serves `be3:stack` (`projects/be3/crates/be-wasm-stack-api`:
  `start` with the staged apps, their type modules' session tags and whether the dev
  workspace opens, `stop`, which answers once what open blocks held is kept, the `saving`
  watch, and `core`, `ask-core` and `make-secret`). It answers those three from be-host-core's
  `StackState`, as be-host answers a root from its own, over the accounts in its own
  `/data/accounts.sqlite3`, apart from be-host's, which are never handed over: natively under the
  root be-host keeps none. From `start` until
  `stop` it runs the block stack itself for the account and organization the person has open
  (`InstanceCore::run`, as be-host's frame does), so the account's token and identity never
  leave it; a letter posted between its steps wakes it (`instance::Stack::executor`), and a
  command the step's counts sent the worker asks for the step that runs it
  (`Executor::ask_for_woken`). It reaches that state through be-host-stack's
  `instance::Core`, since be-host-stack cannot link be-host-core, and
  projects/be3/crates/be-host-stack-instance hands it be-host-core's `instance::InstanceCore`. `be3:root`
  shares `be3:stack`'s `types`. The input remapper runs on
  `be_wasm_host::sandbox` (projects/be3/guides/desktop/login_session.md, Input remaps). In
  the browser the same `Server` answers an app from be-wasm-sandbox-host's `web`
  half: each instance is a web worker of its own (`WebGuest`), started from the
  URL be-host-runtime's `worker_file` maps the name to (the native loader maps
  it with the same function), and linked by be-host's `web/worker.js`, which
  links it as `app.js` links an app but opens no gpu device. A module from
  bytes is compiled on the page with `WebAssembly.compile` (once per page for
  the same bytes, by the SHA-256 `crypto.subtle` takes, while anything holds
  the `Module`), with its memory imported as natively
  (`be_wasm_dylink::importing_memory`, which both share), and refused if it
  imports anything else but its transport. The rewrite runs on the page,
  synchronously, in one pass over the bytes; if modules from bytes grow large,
  move it to a worker. Each instance of it is a worker the
  page posts the compiled `WebAssembly.Module` to (`WebGuest::start_module`),
  with the pages of a memory capped at the instance's `memory_limit`, which the
  worker makes and instantiates it with. The browser cannot cap a staged app's
  worker's memory.
- **The root guest.** `projects/be3/crates/be-wasm-root-host`'s `Root` runs a root guest
  (projects/be3/plans/host_as_platform_adapter.md, The root guest) on the calling thread,
  stepping a `be_wasm_host::App` inline rather than on a thread of its own.
  `Root::frame` starts the root's `frames.frame` op (`be3:root`,
  `projects/be3/crates/be-wasm-root-api`) and steps the root until it answers; while the
  frame is unanswered (pending) it serves the root's calls (the sandbox, and
  `host.deadline`, held until the frame's deadline passes and answered at once
  outside a frame or after it) and waits on a bell
  that the root's instances, compiles and own wakes ring, giving up on a root
  still busy `with_patience` (`STEP_TIMEOUT`) past the deadline.
  `Root::input` starts the root's `input.deliver` op with the window's input,
  in the window's physical pixels with their scale to the root's point, which the
  root reads them in (`Root::input` in be-sdk-root), each with the frame clock's time it was sampled at when the platform said
  (be-lib-ui-types' `Timed`s in `input::encode`, since be-wasm crates use only
  be-wasm ones), which the root takes in with the frame being drawn (on the page, at
  its next resume), or else ahead of the next frame, so it routes by the
  layers it drew last; the host does not await the answer, which the root
  gives once it has routed. `Root::drag_files` (`input.drag-files`) hands it
  files dragged over the window from outside it, in order with that input:
  a dropped file goes by an id the host keeps it under, never its bytes. The
  root reads it a chunk at a time (`host.read-dropped`, which the host reads
  off the frame's thread) into the stack (`stack.store-dropped`), which seals
  it as a part of the block of the editor it was dropped on, held by that
  block's open replica; the editor then hears it as a `be3/stored-files` clip
  (be-sdk's `StoredFile`) and makes a block of the part (`Blob::stored`). A
  file picked for an editor (`Host::pick_file`) goes the same way: the host
  keeps what its platform picked by an id (`host.pick-file`), and the root
  streams it into the block of the editor that picked it, or of its nearest
  placer for an editor of no block (a creation's dialog), before answering
  the pick (be-sdk-root's `stack::store_file`); beui's own picker, which hands
  over the bytes, is refused under an app.
  The new block's first write reseals the part under its own key a piece a
  step of the stack's (`resealed` in be-host-stack's worker, awaiting
  be-wasm-ops' `guest::next_step`), so no step of the stack's grows with the
  file. Each leg wakes the next: the host relays what the root asked of it
  after the frame it asked in, as well as before the next, and answers it
  once read.
  The stepping is `Core`, shared with the
  browser's half (`web`), where the page may never wait: `Root::load` compiles the root with `WebAssembly.compile` and
  instantiates it on the page, answering its transport itself, and
  `Root::frame`, called from `requestAnimationFrame`, steps it as far as it
  goes and returns. Whatever the root waits on queues a microtask that resumes
  it (its wakes name it by number, since a wake is `Send` and the page's
  values are not), as does a timer at the deadline and at the patience past
  it. A root steps for `SLICE` (4 ms) at most at once, at least one step, and
  one with more to do resumes as a task of its own (a `MessageChannel`
  message), so a busy or self-waking root never holds up the page's input and
  rendering. The frame goes to the callback `frame` was given, inline if the
  root answered at once. A frame says when the root wants the next
  (`frame-done`'s `next`, in the frame clock's time; none while it wants
  none) and what it owes now, in words (`owes`: a child starting, a frame
  due or in flight, or a present held for its next frame; not an animation
  or a frame wanted later), which be-host's busy list shows, and natively
  `Root::on_wake` tells the host whenever the bell rings, so a host that
  draws on demand draws for both and counts as busy only while one is owed.
  A frame also says what the root asks of each of its windows
  (`frame-done.windows`, the host's own first): its input
  method's area (`ime`), the cursor shape by its CSS name (`cursor`), the
  pointer lock (`pointer-locked`), every sample of the pointer's moves
  (`every-sample`) and its accessibility tree. While its windows show as overlays in the host's
  window, be-host hands the root the pointer's input over one as that window's, in its points
  (`Surfaces::retarget`, a press holding it there until let go), and the keyboard's to the one
  last pressed in; it shows the cursor and pointer lock of the window under the pointer and the
  input method and pastes of the one last pressed in, and grafts each window's tree where it
  shows. `host.fonts` answers the fonts the host bundles as the
  app protocol's `Fonts` (be3:ui's, which beui-font-skrifa's
  `FontSources::of_faces` reads and `FontSources::to_fonts` writes), encoded
  (`Root::with_fonts`; be-host's `root_fonts`), which a root
  asks once, draws its text in and tells the apps it embeds; `host.fallbacks`
  answers faces from the system's fonts for characters those lack
  (`Root::with_fallbacks`, beui-font-skrifa's `system::fallback_fonts`; none on
  the web), which the root asks for each app that misses one and for its own
  surfaces. `host.notices`
  answers the host's own notices (what of its own failed, or why it refused
  something, each with the report it offers to copy and the link it offers to
  open: `be3:stack`'s `notice`, which the stack's instance serves its own in
  too) once they differ from the generation the root saw
  (`Root::show_notices`), so the root hears each change as a watch's answer
  rather than asking again, and shows them (as toasts). The root copies a
  report and opens a link with its own host (`host.copy`, `host.open-page`),
  and `host.dismiss-notice` tells the host a notice is gone, dismissed or
  done, which the host takes after the frame (`Root::take_dismissed_notices`)
  and lets go of, an account's notice on the server too. The clipboard is the host's: `host.copy`
  puts a copy's items on it (each the app protocol's `ClipItem`, encoded; a lazy
  one rendered as the root copies, since the host never asks back for one), which
  the host takes after the frame (`Root::take_copies`), and `host.paste` asks
  for the first of some formats it holds, which the host takes
  (`Root::take_pastes`), reads from its clipboard and answers by id, in a
  later frame if its platform is slow (`Root::answer_paste`); `host.paste-shortcut`
  says whether the host delivers Ctrl+V as a paste itself, as a web page does
  (`Root::with_paste_shortcut`), so the root does not ask again; `host.share-sheet`
  says whether the host's window has a share sheet, as its runner finds before
  each frame (`Root::set_share_sheet`), and `host.share` hands it a clip's items,
  which the host takes after the frame (`Root::take_shares`); such a host
  reads its paste event as the formats the focused surface takes, which
  `frame-done.pastes` says. The host trusts its root with the clipboard as it
  trusts no app: an app it embeds never calls these itself, and the root reads
  a paste for one only for its screen with the keyboard, handing what it brings
  to that screen only while it still has the keyboard (be-sdk-root's
  `Embedded::paste_shortcut`). `host.watch-statistics` says whether
  the root shows the host's statistics (its debug panels), which the host
  measures only then (`Root::watching_statistics`), and `host.statistics`
  answers them once they change from the generation the root saw, as
  `host.notices` does (`Root::show_statistics`): performance and memory rows,
  each a heading or a measurement's latest, average and peak as the host words
  them, and the file the memory statistics are written to; `host.memory-history`
  is the memory over time a graph draws, a point a minute, a watch of its own
  since the rows change every frame (`Root::show_memory_history`). The session's
  screen lock is the host's: `host.lock` is a watch of it (locked, checking,
  why the last password was refused, whose session, the power actions offered;
  `Root::show_lock`), `host.lock-session` and `host.lock-power` ask the host to
  lock or to do a power action, and `host.unlock` hands over what was typed
  (be-wasm-password's `Password`, the type the login session's lock and PAM
  take too) and answers nothing: the host takes one at a time
  (`Root::take_unlock`), only into a locked session and not while one is
  checked or while the lock has a `retry-at` (the wait after failures, its
  rate limit and the guard against guessing, which lasts until the host shows
  the lock again with none once the wait is over), checks it, drops it, which zeroes it,
  and shows the lock as it then stands. The call's arguments are zeroed once
  decoded (the bindings' `secret` option, for this call alone) and the frames
  that carried it once read; the guest's own buffers are not. The block
  stack's state the root reads of the stack's instance it reaches, through
  `be3:stack`: `saving` is a watch of whether the person's changes are saved
  (unsaved, the saves finished, the changes not yet sent, the sync's state),
  apart from anything slower since it moves at the rate the person types, and
  `core` one watch of the rest, a `core-view` with a field per area (`unsent`,
  the blocks whose changes could not be sent, and why, as data the root words;
  what the stack waits for the person to do, `waits-for`; the accounts, the
  sign-in in progress and why one failed; the organizations and the invitation
  opened; whether the person is choosing a session, the sessions and profiles,
  and the block of the session it shows). `host.core`, a `host-view`, is what
  only the host knows: its failure, its About and whether it closes
  (`Root::show_core`). One call of the instance, `ask-core(core-command)`, takes
  a case per request of a stack's area (restoring or discarding unsent changes;
  opening, forgetting and adding accounts; listing, opening, creating and
  joining organizations; the invitations, members and agents; contacts, share
  links and leaving a block; switching organization and the discard it waits
  for (`core-view.switch-discards`), since the stack knows the changes not
  saved; recovery, unlocking and pairing; sessions and profiles), and
  `host.ask-host(host-command)` takes the host's own (the theme, restarting,
  closing, the inspector; `Root::take_host_commands`). Closing goes through the root: the host asked to close
  (its window's close, a login session's log out) tells the root (`host.close-asked`,
  `Root::ask_close`) and stays open; the root reads `saving` of the stack it reaches, asks the
  person to discard what is not saved, if anything is, and closes the host
  (`host-command.close`), as its menu's Close does. `saving.losing` counts what deleting this
  device's copy of the blocks would lose, which the root's failure card says. `host.open-page` opens a
  page in the person's browser with the host's own capability (the browser sign-in's;
  `Root::take_pages`), and none in a login session, whose own sign-in shows it; the stack's
  instance hands the pages it asks to open over through `be3:stack`'s `sign-in-pages`, which
  a root reaching the stack through it opens with `host.open-page` as sign-in pages, but for a
  host that opens a page only within a press (`opens-pages-only-in-a-press`, the web's page),
  where the person presses Open browser instead. The
  settings the host applies itself (projects/be3/guides/blocks/workspaces.md) go between the host and a
  stack's instance through the root, which holds the layer blocks it names itself:
  `host.apply-settings` hands the host each layer's
  settings as the instance holds them, to layer, apply and keep (`Root::take_applied_settings`),
  and `host.settings-writes` hands the root the host's writes to them, once there are some
  (`Root::write_settings`); `host.apply-remap` hands it the input remaps the instance reads
  from the remapper block those settings name (`be3:stack`'s `remap-run`,
  `Root::take_applied_remap`).
  A secret the stack hands the person (an
  invitation's link, a new agent's credentials, the recovery phrase, a
  pairing code) comes from a call of its own, `be3:stack`'s `make-secret`,
  answered once with it, never in the view. The root
  holds what it has open and what it asks the person itself. A secret the
  person types into a command (an account's gateway token, a pasted
  invitation, contact or share link) is a `password`,
  zeroed once decoded as `host.unlock`'s is: the bindings' `secret` option
  covers every type holding one, which derives `Debug` alone. Keep changes is the platform's: `host.displays` is
  a watch of whether the host asks to keep display settings that just changed
  (the round and `revert-at`, the frame clock's time the host reverts them
  unless kept, answered or not; `Root::show_displays`), and
  `host.answer-display(round, keep)` answers it, an answer to a round not
  asked now being dropped (`Root::take_display_answers`).
  The input method
  needs nothing more: the platform's input-method events reach the root as
  input, which its router hands the focused surface, and the field that
  surface edits is `frame-done`'s `ime`. Choosing and saving files are the
  platform's own dialogs, which `be3:root` does not carry yet. `frame-request` carries the frame clock's
  time and the host's wall clock (`wall-clock`), the only clocks a root reads, the host's
  time zone (`utc-offset`, seconds east of UTC), and its windows (`windows`: the host's own
  first, then each the root opened, by its id, with its size in points and its pixels per
  point), which a root lays its surfaces out in, resizing them as they change.
  A root opens windows of its own beside the host's (be-sdk-root's `OpenedWindows`): it asks
  with be-lib-ui-types' `WindowRequest`s (`frame-done.window-requests`, in their encoding),
  names each window by the id it chose in its layer list and input, and hears what came of
  them as `WindowReport`s (`frame-request.reports`). be-host shows each as a beui `Window` of
  its document, drawing that window's layers (`src/root/window.rs`), so beui hosts it as it
  hosts windows on the platform: a window of its own where the platform opens them, an overlay
  in the host's window under winit. It closes again at once, reporting `Closed`, a window asked
  open by the host's own id or by one open already, and on the page every one. A window opened
  `WindowPlacement::Offscreen` is shown nowhere: be-host draws its layers into a texture on the
  window's device (`Offscreen`, again only when they changed what it shows, or its size did),
  which a layer of another of the root's windows shows by naming it (be-lib-layers'
  `Surface::Offscreen`), at its size in pixels at its pixels per point. Without a GPU renderer it
  shows nothing. It takes no input yet.
  A root, single-threaded as every guest is, starts no threads, and nothing
  it runs waits: it runs on the host's frame thread. The root's
  `paintings` export answers what its surfaces painted, in
  beui-paint-format's `ScreenPaintings`: its own keyed by surface id, and the
  screens of the apps it embeds, which it asks them for (`Embedded::paintings`),
  by the id of the layer showing each
  (`Root::ask_paintings`, answered with the next frame's steps as
  `Root::take_paintings`), for the host's tests. The root draws surfaces of
  its own as an app draws its screens, through `be3:gpu`'s surfaces on the
  host's device, which it may call only when it was loaded on a host given
  that device (`be_wasm_host::Host::new`, as an app is, or
  `Host::with_display`, which gives a pure guest the gpu); its
  layer list names each as `Surface::Root(id)`, and `Root::own_surface`
  answers the texture it presented last, kept from each frame's presents and
  releases, so a surface configured afresh shows its last frame until it is
  presented again. be-host runs a root
  (`projects/be3/crates/be-host/src/root.rs`), be-root unless `--root=APP` names
  another: the staged
  app, whose manifest says `"root": true`, is loaded as an app is,
  linked against the libraries it names, and starts on the window's device,
  which it draws on too, with the host's fonts
  (projects/be3/decisions/a_root_links_beui_as_an_app_does.md); each host frame hands it the
  window's input as the platform delivered it, in its pixels at their scale and with its time,
  which beui's document never hears (`Program::input`), asks it for a frame
  by the deadline it keeps (`FrameClock`), and again in the same host frame while
  serving it sent it something (`Root::host_sent`; up to `ROOT_PASSES`, never
  waiting on an app; drive's `frames` counts the passes), so an app's call is answered in the frame it asked and draws each
  `Surface::Screen` of its list from the texture `Root::surface` resolves, and
  each `Surface::Root` from `Root::own_surface`, as `compose::quad` places it,
  with the window's plain background where the root draws nothing. A window
  with no GPU renderer (`BEUI_RENDERER=none`, as host tests run) has no
  device to give: be-host tells the root it does not draw (`host.draws`), the
  root and every app it spawns (`surface-spec.render` false) get none, and
  each layer is shown by its painting alone. An app told not to render still
  presents each frame it painted, with no damage, so its host knows what each
  screen shows and which still load; what the
  frame asks of the window is beui's window requests (`set_ime_area`,
  `set_cursor_icon`, `set_pointer_locked`, `want_every_sample`), set after the
  document it shows the frame in, whose own the root's replace. The host keeps
  no list of chords the root intercepts: the root takes every key before beui
  sees it and gives its own `Router` its chords (`Router::intercept`). It hands
  the root be-host-base's notices whenever they changed (`notices::generation`)
  and does what the root answers:
  dismisses a notice, copies its report or opens its link. While the root
  watches its statistics it samples its memory, writing it nowhere and parking
  the sampler when the watch ends, and each sample wakes the window; it hands
  the root be-host-base's performance rows each frame and its memory rows once
  a sample came. It serves the root what it keeps of the platform
  (`root/platform.rs`): the login session's screen lock in a login session and
  under `--desktop` (`host.lock`: the password goes to PAM, `host.lock-session`
  locks it, `host.lock-power` does an offered power action; while it is locked
  only a frame that drew the lock screen, `frame-done.locked`, is shown), and the displays'
  question while display settings wait to be kept (`host.displays`), with
  times on the root's clock. What the root
  copies it puts on the window's clipboard (`Context::requests().copy`), and each paste it
  asks for it reads there (`Context::requests().read_clipboard`) and hands back with the
  next frame. `drive
  paint` asks the root for its paintings and places each where its layer
  shows it.
  It keeps the platform alone (`host_platform::Platform`: its data
  directory and state, the settings it applies itself, the displays, input, the
  lock and power, and under `--desktop` the desktop's OS services, as be-host's own
  UI keeps them, `Platform::start_platform`, the host's frame begun before the
  root's for its clock), so it runs as a login session too, and fills `host.core`
  with its failure and About alone: the root reaches the block stack, its accounts
  and sessions through the stack's instance, on the page as natively (the page
  offers `host.stack-start` from the apps it staged, `src/root/page.rs`). A
  root that stops closes the window and be-host exits saying why. Every
  host stages be-root, and Android runs it as natively; the web page runs it unless `?root=`
  names another (projects/be3/guides/running/web.md). The host test
  `shows_its_onboarding` runs it with no workspace, filling
  be-host's window, and
  `shows_its_signed_in_block_stack` with the dev workspace
  too, where it paints the session's view, the workspace app's frame, under the root's menu; the host tests `a_root_in_place_of_the_hosts_ui_*` stage be-sdk-root-testing as
  one, and see a press, a key and a touch reach the triangle it embeds, which
  tints its screen by what it heard, and its dialog take drive's input method
  and the window's clipboard and give the focus back to the triangle. Tests also run a root natively in
  be-wasm-root-host's, and in Chromium
  `//projects/be3/crates/be-wasm-root-web-testing:web-test` and `:web-test-linked` (the
  checks that link the root built on be-sdk-root, which share one root after
  the first), which also serve a guest on the page the sandbox for modules from
  bytes. That page is the crate's
  `:web-module`, a program-role module through wasm-bindgen, and reads
  be-wasm-root-testing's constants as a library: only that crate's `:module`,
  built with its `module` feature, exports a guest's entry points, so the page
  links none.
- **Apps in a root.** A root guest embeds apps with `projects/be3/crates/be-sdk-root`, the
  host's half of the app protocol run inside the root. `Embedded::spawn`
  spawns a staged app's entry point through the sandbox and runs it as its
  host: be-sdk-app-host's `Wire` over the instance's channel, which a task on
  the root's executor hears (`be_wasm_ops::guest::spawn`), and a `Run` with
  its session, pacing and holds. The editor and its screens are queued until
  the hello; `Embedded::frame` asks for a frame when the pacing says one is
  due and answers once the app presented, which the root races against
  `host.deadline`; `Embedded::layer` names a screen the app painted as a
  `Surface::Screen`, scaled from its pixels to its points. `Embedding` routes
  each window's input (`Windows`: a `Router` per window over the layers drawn
  last) and sends what lands on a screen to its app as `AppCall::Input`, at
  the time it was sampled and with every sample while the screen asks for
  them. `Embedding::requests` is what a window asks for the screens it shows:
  the cursor of the one under the pointer, the pointer lock while the focused
  one holds it (`Embedding::drew` grants it to the focused screen that asks
  and takes it back from one that stops or loses the focus; one whose lock
  the platform released gets it again only once it stops asking and asks
  anew), and every sample
  while one shown asks for them. A screen the root asks with windows
  (`screen-request.windows`: the session's, when the host says it shows the
  editor's windows as its own, `editor-app.hosts-windows`) has the windows its
  editor opens floated by the root (be-sdk-root's `floating`, over
  be-sdk-window-stack): `Embedded` adopts each from the layout commit that
  opens it and asks for it beside the screens the root asks for
  (`Embedded::show`), and `Embedded::window_layers` names each where it floats,
  bottom first. A press on one raises it; a move or resize it asks for then
  follows the main window's pointer, whose moves the root takes itself until
  it is released (`Embedded::follow_held`). `OwnSurface` is a surface of the root's own,
  which it configures, draws (`fill`, or `acquire` and `present`) and names
  as a layer. `projects/be3/crates/be-sdk-beui-root` draws them with beui: `BeuiRoot` is
  what a root's surfaces share (the device `be3:gpu` gives it, the fonts
  `host.fonts` gave, and the host's clocks, which it pins as beui's now each
  frame), and `BeuiSurface` a beui document run by beui's runner as a program
  of its own, whose one window is the surface, drawn with beui's wgpu
  renderer (`Renderer::draw_onto`, as an app's screens are) into the
  surface's texture (`be_wasm_gpu_guest::texture`). It hears what the router
  lands on the surface (`BeuiSurface::input`, from `Embedding::input` and
  `drew`) in its points, draws when it heard input, was woken or a frame it
  asked for is due (`BeuiSurface::next`, which the root folds into
  `frame-done`'s `next`), and paints what it drew (`BeuiSurface::painting`).
  `BeuiSurface::enter` runs code in its document, to set the signals it reads
  from outside, and `BeuiSurface::overlay_area` is where its overlays took
  the pointer, in its pixels: a layer showing only overlays over a clear
  document takes that as its hit area, so what lies under it takes the rest.
  A document's window copies to and pastes from the host's clipboard
  (`host.copy`, `host.paste`), and `BeuiSurface::ime` is its focused field's
  input method area in the window's points, which the root hands its host
  while that surface's layer has the focus (`Embedding::focused`).
  `Embedding::intercept` hands chords to the root's own layer, ahead of the
  focus, in every window, and `Embedding::focus` moves the keyboard to a layer
  or takes it from all, telling the layer that had it and the one that gets
  it (a layer the window was not drawn with last cannot take it, and a layer a
  list leaves out is forgotten, with the focus, presses and keys it held); a root's own dialog uses both (projects/be3/guides/beui/overlays.md, Modals and
  dialogs).
  Input for a window the last list leaves out is still routed, against the
  layers it had last, until its presses lift, and only then its router goes,
  the surface it focused hearing `Focus(false)`; one never drawn routes
  against none. A screen that went still hears what ends a press. When the
  last `Embedded` of an app goes (`Embedding::remove`), its instance stops.
  `Embedded::spawn_block` embeds a block's editor that the stack's instance the root reaches
  opens and serves. be-sdk-root makes these calls, and `saving`, `ask-core` and `make-secret`,
  of that instance (`stack::reach()`, `reach_through`) through `be3:stack`:
  - `editor-of` names the app, once the stack read the block's listing;
  - `open-editor` opens the editor in it, which the instance does with be-host-runtime's
    `Forwarded`, whose connection's ops carry be-wasm-ops' `RELAYED_BIT`;
  - the root's `Wire` sends the instance every frame on those ops and on what the app starts
    under them (`Wire::take_forwarded`, through `forward`), and relays its answers unread
    (`forwarded`, `Wire::relay_forwarded`);
  - what the root shows of an editor's children, what it saw of them and what its docks have
    for the editor, the instance tells the editor (`show-children`, `tell-placer`, `dock`;
    projects/be3/guides/apps/children.md, Under a root).

  An instance the root lets go of, or one that broke the protocol, the stack's instance stops
  serving after closing its editors (`Forwarded::close_all`), which detach from their blocks'
  replicas as a closed editor does.

  What else an app asks of a host the root refuses (`Wire::refuse_unserved`: block calls,
  host services, the network, the shell but `tell`), and it restarts nothing.
  Once an app runs it is told the fonts `Spawn::fonts` carries, those
  `host.fonts` gave the root, and UTC as its offset (`Run::tell`).
  `Embedding::wants` is what its apps want of the root's frames, which a root
  answers as `frame-done`'s `next` and `owes` (`Embedding::owes` words it): an app starting or shutting
  down owes its hello or its going and wants a frame by `FRAME_TIMEOUT`; one
  that runs and draws owes a frame due or in flight, and wants one at once
  while one is due or it animates, or when its pacing says; one with no
  surface or that closed wants and owes nothing. What the stack's instance forwards
  an app (`be3:stack`'s `forwarded`: a screen it asked anew, an answer) is a frame
  due, as `Run::send_for_frame`'s messages are, so the root owes it until the
  app draws it: a host waiting for its root to settle never ends between the
  relay and the app's own `FrameNeeded`. A `FrameNeeded` heard later
  in the same step, after the frame was done, is not in `frame-done`: be-root
  compares `Embedding::wants` after every step with what its apps wanted when
  its last frame was done, and wakes its host when they want a frame sooner or
  owe one (`Root::stepped`), else the host sleeps with the frame owed. The wake
  asks for a frame at once, even when the sooner frame is due later. be-sdk-root-testing is a
  root built on it, which fills its own surface with `ROOT_COLOR` and draws a
  strip over it with beui, a line of text in styled components, under the
  triangle's screen, its host's notices as styled `Toasts` over
  everything, on a layer listed only while one shows, hit only where they are
  and never taking the focus, a dialog F2 opens over a scrim, and a panel of
  its host's statistics F3 opens and closes, as lines of text, and a bare lock
  screen while the session is locked: a fixture, nothing in it the product's, which be-wasm-root-host's tests run with the
  triangle on a stand-in device, and be-host's host test with `--root=APP`. be-root
  (projects/be3/decisions/the_real_root_is_its_own_crate_not_the_testing_root.md) is the root be-host
  runs by default, filling
  the window it is told of: the lock card and the host's panels its session places (the
  Performance panel with its memory graph) as a person sees them, the toasts and the slow save's toast,
  the question of keeping display settings, the block stack's onboarding and its dialogs, which
  a menu at the window's top right opens, its entries
  following `core-view`'s organization, role and status fields; its own tests run it
  as be-wasm-root-host's run the fixture. A root is
  built as an app is (`app_module`, in the `wasi-guest` plan, linked against
  base and beui; projects/be3/decisions/a_root_links_beui_as_an_app_does.md); only
  be-wasm-root-testing, which draws no UI, is a pure guest (`pure_guest_crate`), built in the
  same plan.
- **V8's heap.** No guest may declare garbage-collected types (structs,
  arrays) or more than one table, and a table holds at most a million entries
  (`engine::Shape::bounded`): V8 stops delivering a termination once an
  isolate's heap is held at its limit, so a guest that could fill it could not
  be stopped. Each isolate's heap is limited too (`HEAP_LIMIT`), as a
  backstop. A toolchain that starts emitting wasm GC for an app meets this
  first.
- **V8's stack.** A guest's stack may grow to near the end of its thread's stack, however deep
  in it the guest is entered: after each lock of its isolate, be-wasm-host sets V8's stack
  limit from the thread's real stack end (`engine::limit_stack`, `STACK_MARGIN` short of it, or a quarter of a smaller stack),
  since V8 would otherwise allow a fixed size below where the thread first locked the isolate.
  The v8 crate does not bind `Isolate::SetStackLimit`, so it is called by its C++ name.
- **Traps.** A trap's backtrace is V8's stack (`--stack-trace-limit=100`);
  `BE3_PERF_MAP` turns on `--perf-basic-prof` (projects/be3/guides/performance.md).

Under the root, be-sdk-root's `Embedded` shows each view of an instance and
`Children` places what it embeds (projects/be3/guides/apps/children.md, Under a root). In beui, an `Embed`'s `on_place` hears a
placement at once, but being unplaced only if the frame ends with it so: an
`Embed` whose node moves to another parent in one frame (a kept panel dropped
into another dock pane) is never heard unplaced, so its app neither hides nor
presents again for the move (`EmbedState::hold`, `Document::show_content`).

## The layer list

Every surface a window shows is drawn from a `be_lib_layers::Layer`
(projects/be3/plans/host_as_platform_adapter.md, The layer list): its surface by handle (`Surface::Screen` or
`Surface::Anchored` for an app's, with the runtime's slot, `Surface::Root` for the root's own,
`Surface::Host` for a program window), a transform from the surface's pixels to the
window's points, the clip in its pixels, the rounding of its own corners and its opacity.
The root makes each frame's list (be-sdk-root's `Embedded::layer` and `Embedded::kept_layers`
for an app's screens, `Windows` per window) and hands it to its host.

Natively be-host draws the list in its window as one drawing (`Surfaces` in
`src/root/window.rs`): each texture the root resolves (`Root::surface`, `Root::own_surface`)
placed as `beui::native::compose::quad` places it, and under `--desktop` each program window the
root placed. When a frame lists the same layers in the same order, it redraws only where a
layer's place or texture changed, or where a present said its surface changed
(`changed_area`), so an app's frame recomposites its own layer and not the whole window. On the
web each layer shows in a canvas of its own (projects/be3/guides/running/web.md, A root on the page). The
window's input goes to the root, which routes it between surfaces over the list's hit test
(be-sdk-root's `Windows`; projects/be3/guides/beui_keyboard.md, One input path).

A beui window can also be composited from a list its own drawings make (`beui_draw::compose`,
turned on by `composite_windows`, which be-host-runtime's `presenter::install` calls natively;
beui-renderer-wgpu's `composite.rs`). The renderer (present.rs's, and each display's in
beui-platform-drm) renders the UI into textures of its own: `Surface::Root(0)`, and above each
anchored view it shows, one more for what the UI paints after that view (`Root(1)` above the
first). Every drawing that shows a surface lists it (`Draw::layers`): be-host-wayland's
`WindowDraw` and a `TextureDraw` made `hosted` (win32's captured windows) their program windows
as `Surface::Host`. Screens and program windows are drawn in place, in the UI's paint order
(`Placed::inline`), so they blend over what lies beneath them and fade with the groups they are
in; only an anchored view, which lies over the UI, is left to the renderer, which draws the
window from the list in a pass of its own: `Root(0)`, the first anchored view, `Root(1)`, the
next, and so on, so what the UI paints between two anchored views (a second view's scrim) lies
between them. An anchored view inside a group or filter splits the roots after it, so it
ignores the group's opacity and filter, and what the group paints after it lands below it; the
renderer says so once on stderr. Each anchored view shown costs a root texture the window's
size, on top of `Root(0)`.

The renderer finds every drawing the window shows each frame by walking only the displays
that hold drawings (`Display::drawings`), and keeps what each placed while it stays where it
was (`Drawing::identity` and its `DrawAt`), so only a damaged or moved drawing is prepared. It
visits a drawing that placed an anchored view whether or not it is damaged, so the roots split
where it paints; when the anchored views change, the frame is painted whole, since what the UI
paints after them moves between the roots. Finding the drawings costs a walk of the displays
that hold them and their ancestors each composited frame, on the CPU; keeping the list across
frames and patching it from the tree's changes would remove it. The pass draws again only where
the list's damage against last frame's says (`WindowLayers::damage`, each root's own damage
through its layer, overlapping rects merged), which is what `Renderer::scissors` reports and the
e-paper display reads. Paintings are unchanged: they come from `Paints`, not from the GPU.

## Frames and pacing

An app draws only when the host asks for a frame. When something changes what
it shows, it says a frame is needed and waits, so a burst of input is drawn as
one frame. Its last frame says how long it wants to wait before the next; the
host holds that until due and asks once in its own frame, so an animating
editor draws once per host frame and an editor not on screen is asked for
nothing.

Each step's time is recorded per app in the host's performance report (the
pacing group): the whole step, "GPU calls" (the time inside every gpu import
except those that only record into a pass or bundle, such as draws, which are
left untimed since the clock costs more than they do and count in the step;
`be_wasm_gpu_host::only_records`) and "submit".

### When the host asks

The request leaves as soon as the frame's input is delivered when the host has
nothing to lay out (so the editor draws while the host finishes), and otherwise
after the host's layout, at `settle`. A runtime is asked at most once per host
frame (`Pacing::ask`). A child whose placer draws in this frame is held until
the placer's layout commit lands (`request_frames` in be-host-runtime's
`runtime.rs`), so it is asked once, at its new place; `pacing::held_behind`
breaks a cycle of two apps placing each other. Input the host routes always
brings a request: whatever the app answers with a frame (input, an action, a
change it shows) goes through `Run::send_for_frame`, which asks for one if it
sends anything, and the rest through `Run::queue`; both hold it until the
session runs. Input, an action (`run-action`, `node-action`) and an editor's
event (`editor.hear`) come with a frame however a host sends them: `Run::queue`
asks for one for them too (`Outbound::comes_with_frame`), and a root asks for
one for whatever its host relays an app. So an app asks for no frame of its own
for them (be-sdk's `Delivery::comes_with_frame`, in `Runtime::step`): its
`frame-needed` would often reach the host after the host had sent the frame's
`Draw`, while that frame is in flight, and the host would ask for another after
it (`Pacing::need`), an empty frame what comes next then waits behind. Its
other calls (a watch's answer, `commit-creation`, `render-clip`) still ask for
their own. So every event costs a draw request, even one that changes nothing
the app shows, whose frame then presents nothing new. A hover is drawn in the
frame the pointer moved in and nothing follows it (be-host-tests'
`a_hover_in_the_add_menu_is_drawn_in_the_frame_the_pointer_moves`).

The pacing is be-sdk-app-host's (`be_sdk_app_host::pacing`), so any host of the
protocol paces as be-host does: `Pacing` decides when one app is asked and what
its answers count for, `FrameClock` keeps the deadline and settles against it,
and `held_behind` orders placers before their children. be-host-runtime keeps
what it decides from (which apps are asked, their placers, the bell) and sends
the `Draw` itself.

Input reaches an app on its own stream, apart from the screens it is given, so
input aimed at a screen the host just took back can follow the screens that
dropped it: the app ignores it (`be_sdk::session::ClientSession`), and refuses
input for a screen it was never given.

### Settling

After laying out, the host sends each runtime its views' new sizes and places,
asks for a frame where that changed anything, and waits for every answer at
once before painting (`be_host_runtime::settle`, from beui's
`Document::on_laid_out`). When an answer changes what the host lays out (a
placer resizing a child), beui lays out and runs the hook again
(`Document::run_laid_out_again`, up to `LAYOUTS_PER_FRAME`), so the resized
child is drawn in the frame its placer moved it.

It waits until the frame's deadline (`FrameClock::deadline`): the display's
next present less the time the host's own work after settle has been taking.
While a driven host's clock is stopped (projects/be3/guides/running/drive.md) it waits for
every answer, up to `STOPPED_CLOCK_FRAME_BUDGET`, so a slow machine does not
change which frame shows an answer, and an app that ran out of time is drawn
again only once the clock moves. For the same reason each of its frames starts, with the same
budget, only once the block store has run every command sent to it that it does not hold for
the server and its type modules have settled (`be_host_stack::finish_commands`, in
`begin_host_frame`), and the poll first waits for every app's steps to finish, those it woke
itself for included (`finish_steps`, `Worker::idle`); each logs what it waited on when it gives
up. So what an app or the block store sends between frames (a dock request from a tap, a layout
or present the host did not ask a frame for, a block's content) lands in the frame after the
one that set it off, however fast their threads ran, as long as no frame runs between the
driver's commands (`drive step on`; projects/be3/guides/running/drive.md, The clock, has the measured
rates). A
command the block store holds for the server (a version sealed behind the server's order, one
behind an upload or the lane, one waiting for the outbox to drain) is not waited for, so a
device offline or with a silent server still steps.

A stopped clock never moves past the frame an app drew in, so an app's `repaint_after` is
answered by the host frame instead (`Pacing::asked_by`): an app that is not animating and asks
for a frame at once is asked again in the next host frame. One that asks so after every frame
keeps the host from settling, so `drive settle` times out; an animation waits for
the clock to move, so it settles.

### Layout and present commits

Everything an editor lays out against is followed by a `configure` with a
serial. Each frame the app draws comes back as two commits with the serial it
last heard (projects/be3/decisions/app_frames_split_into_layout_and_present.md): a
`LayoutCommit` as soon as it has laid out (view sizes, frame reports, window
requests, child placements, docks), then a `PresentCommit` with the painted
surfaces. The host places and asks the frame's children to draw while the
parent paints. It reads a frame's placements against the state at that
frame's serial (`be-sdk-app-host/src/sent.rs`): a view it anchored was placed against its
view's anchor space at that serial, so one whose view moved since (a scroll, a pan) is moved as
far until the app lays it out again (be-sdk-app-host's `anchored::anchor_shift`), by be-host and
a root alike.

A present commit answers the input sent before its frame was asked for
(`Pacing::answered`) unless it sets `input-waiting`: be-sdk-beui-platform does when input for a
view whose window its frame opened was taken in only after that frame
(projects/be3/guides/apps/framework.md), and the host then counts the next frame, up to
`INPUT_WAITING_FRAMES` in a row.

A view placed to fit its content (`ScreenRequest::fit`) that measures new content in a frame is
placed anew at its new size in that frame (`layout`, before the commit), but was run at the size
it had: be-sdk presents none of that frame's painting at the old size (`Surfaces::lay_out`), so
the surface stays fresh, and asks for the next frame (`frame-needed`), which draws it at its new
size. A host need not know to lay such an app out again.

Only what draws the frame (texture, layout, placements that move existing
children while none comes or goes) is applied at once; the rest (children coming or going, window
requests) waits for the next `be_host_runtime::poll`, where the browser takes
every answer, so host state changes at the same point on both. It also waits
until the app has sent the `PresentCommit` that follows that layout
(`Laid::presented_by`; the holds are be-sdk-app-host's `holds`, which
be-host-runtime drives: `Holds`, `Shown` and `Presents`), so a child leaves or arrives in the frame whose
painting fills or punches its space: a closed child never shows its hole in
the placer's old painting. The commit's dock messages wait with its children
(`Laid::docks`): which tabs a root shows decides which of the tab bodies it
places are drawn (`docks::resolve`), so the body of a tab switched away from
and the body of the tab switched to change in the same frame. Answers held
after it wait with it, in order. The frame drawn after that layout waits too
(`Runtime::received`, `Holds::waits_for_children`, from the sequence of the last painted present heard
before it, so also when it arrives ahead of its `PresentCommit`): shown at
once, its painting (a stacked dock's bar showing the document opened from the
files) would sit a frame over the children it replaces. It is shown at the
poll that applies them, in the same host frame. Since that painting waits, the
children that only move in the same layout, and the views' sizes (a fit
child's), wait with it rather than change a frame early. A stop or restart
drops a frame held this way. Holding it never lets the app draw into the
texture on screen: each surface has two textures; the app presents only to
answer a `Draw` (`be_sdk::runtime`); the host sends no `Draw` while one is
unanswered, and at most one a pass, after that pass's poll; so the next `Draw`
goes out after the poll that shows the held frame.

A driven host can take presents in late (`drive present late`, `host::presents_late`): outside
a poll, `Runtime::pump` holds everything an app sent from its first present on (`late`), and
the app's presented frame with the worker, and settling counts the app as answered once only
those are owed; the next poll hears them first. So a host test reaches the frame between a
layout and its present, as a present that misses its frame's deadline does
(`on_a_phone_opening_a_document_from_the_files_steps_frame_by_frame_with_presents_late`).
A driven host can also hold one app back (`drive hold APP`, `host::holds`): `Runtime::take_in`
keeps everything the app sends (`withheld`), shows none of its frames, and `busy` counts the app
settled, until the hold ends and the next poll hears it all, after `late`.
A root does both for its own apps (`frame-request.presents-late`, `frame-request.held`). While
the driven host's clock is stopped (`frame-request.clock-stopped`), a root also keeps everything
an app sends after the frame it asked of it was answered (its answers relayed through the host,
the work it goes on with) until the root's next frame starts, which takes it in first, for every
app it runs, one it frames no more (its editor closed) too (be-sdk-root's `Deferred`,
`take_in_deferred`), and the root owes that frame meanwhile: under `drive step on` the host settles every app between frames, so that lands in
the same frame however soon the app's thread sent it. Everything is held, an answer to the
root's own asking too (the app's paintings, which drive's `paint` waits a frame for). Only an
app whose child shows is asked for frames, so one the root let go of (`Embedding::remove`, its
child closed) would hold them for good: it answers `paintings` with nothing, even while the
root waits for it, as one that stopped does.

A view its app has not reported a frame of yet is backed by a color rather than what lies
behind it: be-sdk-root's `Embedded::backdrop` answers the view's last reported backdrop, or
before it reported, the one the app last reported for a view it does not anchor, and be-root
fills its own surface, under everything, with the backdrop of the view its session shows
(`settle_backdrop`).

An app's layout that leaves out a view its host still holds (a dock tab, or a dock bar hidden
with its tab) lets that view's surface go, and the host keeps the view's last frame
(`Shown::keep_left_out` in be-sdk-app-host's `holds`: its placement, textures and painting)
until the app's new frame of it has been drawn, so a text's format bar never blanks for a frame
when a tab switch brings it back before its app answers. The kept frame goes when that frame is
drawn, the instance closes, or the app restarts, and only the eight views of an app hidden last
keep theirs (`MOST_KEPT`): one hidden longer may show empty for a frame when shown again.
On the web the kept frame is a canvas: the page hides a canvas whose surface the root's list
names unshown or whose app still holds it, rather than removing it, with what was last drawn
into it, and a layer that shows that surface again takes it back (be-host's `Canvases`
in `root/canvases.rs`, which `root/page.rs` drives). No worker draws into the page: each app's worker sends a picture of each
present of a surface the page shows (the gpu shim's `export_surfaces`, an
`ImageBitmap` in its step's report), which the root's sandbox keeps with the
frames that carry the present, the root host hands over once it stepped the root
with those frames (`Root::take_pictures`), and the page draws into the surface's
`bitmaprenderer` canvas as it shows the layers of the frame that took the
present in, in the same task: a present and the layout that places it show
together, never one without the other.

A root keeps the same frames (be-sdk-root's `Embedded`, through its `Run`'s `Shown`): what the
app last painted of each screen of an editor the root still asks a screen of, but no view the
app anchored or window it opened, which may be an earlier surface than the screen's layout's
(`Shown::keep_left_out` takes the frame to keep from its host). It lists each kept frame its
frame does not show as a layer that is not shown (`Embedded::kept_layers`, added by
`Embedding::drew`), and shows a screen shown again from the kept frame (`Embedded::layer`) until
the present that draws it anew is taken in; where that present did not paint the screen, the
kept frame goes back to being what the app last painted of it, until it paints it, so the
screen never leaves the list in between, and is kept again if it is hidden first. A layer list
names a
surface whether it shows it or not, and the host keeps what a surface it names showed after its
app let it go: natively be-host hands the root host the surfaces its frame's list names
(`Root::retain` in be-wasm-root-host, be-wasm-host's `Instance::retain`, which holds a texture
an app let go of until then), and on the page a canvas the list names unshown stays hidden.

An anchored view the app closes leaves the same way (`Runtime::place`, `Shown::place`): the app sends
its screens ahead of the frame's commits, and the host keeps the closed view, showing its last
frame, until the present that follows and, where it composites the app's surfaces, that present's
pixels have arrived. What the view showed may have moved into another of the app's surfaces (a
dragged dock bar settling back into its band), so it is never missing for a frame in between.

A child that has taken its parent's frame does not wait on the parent to learn
where the camera put it: the host moves it with the camera itself and asks
both editors in the same frame (projects/be3/guides/pan_and_zoom.md).

### Events for the host

What an instance asks of its host one way (to leave its frame, move its view, open a
block, its focus, the child it gives the keyboard to, ...) has no owner in a headless
runtime: be-host-runtime's `Outside` hands only a dock that shows the instance its details
and menus, and drops the rest. Under a root, the stack's instance serves editors and the
root acts on what they ask.

### Late answers and idle editors

An editor that answers late is shown in a later frame without holding the host
up. Until then its last painting is drawn at the size it was painted, from the
view's top-left, never stretched, until the app reports the new size. A
present says the placement each surface was painted at
(`presented-frame.painted`), which the root keeps per surface and makes the view's layer from
(be-sdk-root's `Embedded::layer`: the surface at the size and raster it was painted at, placed at
the view's origin), never from the size the layout asked for, since a layout commit can land
before the present that brings textures of its size. Natively the size is the canvas's
(`PresentedTexture::size`), the part of the texture from its top left the frame
painted: the host's gpu makes a canvas that is resized textures in 256-pixel
steps larger than it and keeps them while it resizes within them
(`be_wasm_gpu_host`'s `fits`), so a pane springing between sizes does not make
two textures a frame, and makes it textures of its own size again once it held
one size for 30 presents (`SETTLED`), so it draws nothing beyond it; one that
presents fewer times at a size keeps its larger textures until it does. A host
draws that part alone, giving a layer the texture's own size when it draws it,
since a root names layers at the painted size. The guest
renders at the texture's size and lays out at the canvas's (`PaintTarget`'s
`texture`). In the browser
a layer's canvas keeps its natural size, that of what was last drawn into it,
placed with a matrix from its pixels and clipped in them
(be-host's `canvas_style`), so the browser never scales it into a box of
another size. A block preview is a picture and is fitted to each place it is
shown at. In the browser the answer always lands in a later frame, since the
host cannot block on a worker: the first frame after a page grows shows the
workspace's old frame, and beyond it the workspace view's backdrop, which be-root fills its own
surface with under it (`root-grown-web-host-test`).

Each frame an app draws is two steps of its guest: one lays out and sends
`laid-out`, the next paints. The calls an app makes without waiting on them
(`layout`, `laid-out`, `frame-needed`, `missing-characters`) are answered with
the next thing the host sends it (`Wire::acks`), since an answer alone would
step it for nothing.

A call that changes nothing drawn costs no frame, and a frame runs only the
instances something touched, so an idle instance costs nothing. Work off the
frame runs in a worker (projects/be3/guides/adding_an_app.md, Workers; the PDF editor
renders pages in one): its answer wakes the host, which steps the app with it,
and the app asks for a frame through `request_repaint` or a
`be_lib_window_system::app::Waker`.

## Headless

`be_host_runtime::Headless` runs the same runtime with no beui: no window, no
presenter, no gpu and no audio output (`install_headless`, so an app that asks
for the device is told there is none, and one that plays sound is refused its stream, which
its player shows as an error). It
steps when something wakes the host, or when the runtime asked to step again,
rather than when a display wants a frame: a step starts the host frame
(`begin_host_frame`), then `begin_frame`, `poll`, `flush` and `settle`. Nothing in it is laid out or painted, so it runs only instances with no
screen, host components (projects/be3/guides/apps/host_services.md, "Host components").
The runtime keeps passing while one runs (`Instances::has_hosts`) without
asking for frames. Libraries are trimmed to what the apps with a host component
import (`keep_exports`), since no other app runs there and `be` stages the
others' manifests alone.

`be` runs them this way, one host component per `be_tool_cli::hosting::Hosting`,
on a block stack it has already started and connected:
`Hosting::start(block, type, client)` finds the app whose manifest's `hosts` names
the block's type, starts a `Headless`, opens the component with `be_host_runtime::host`, and fails, naming the
app, if it could not start. `run_until` steps it until a condition holds or a time
passes, and dropping it closes the instance and steps once more so it stops cleanly. Its
graph calls and host services are answered by be-host-stack as be-host answers them,
within a host component's reach (projects/be3/guides/apps/host_services.md, "Host components"), so
nothing it may call needs a person or a screen. be-tool-cli's
`be_runs_an_apps_host_component_with_no_display` runs the counter's.

`be BLOCK host` hosts a block from the command line (`be_tool_cli::hosting::host_block`):
it signs be-host-stack in as the account `be` signs in as (`session::stack_config`), holds
the block's replica open (`be_host_stack::open`) so the device is in its session, and runs
one `Headless` for as long as it runs, until Ctrl-C. Whenever no other device hosts the block
(`be_host_stack::may_host`) it starts the type's host component, which claims the lease
(`restart_host`, projects/be3/guides/blocks/hosted.md, "Who hosts"); while another device hosts it, it closes
the component and stands by; it says which as the server names who hosts, and refuses a block
the account may not edit. It sleeps until the stack, the app or a stop wakes it
(`hosting::wake`); the first Ctrl-C stops it, closing the component, and a second exits at
once. Its stack keeps its data in `cache/host/<organization>/<account>`, which it holds as
be-host holds its data directory, for the life of the process, so a second `be ... host` of
the account and organization on the machine is refused before it starts
(`session::hold_host_data`). be-tool-cli's
`be_hosts_a_block_while_no_other_device_does`, `a_second_be_host_of_an_organization_is_refused`.

`be` finds its apps as be-host does (`be_tool_cli::release`), through
`be_host_staged::discovery` (as the stack settles them, `be_host_stack::apps`): the manifests, the type modules it reads blocks through
(`be_host_stack::types::app_sources`, projects/be3/guides/type_modules.md, "Hosts") and the apps whose
host components it runs. No app's wasm, manifest, type module, list or hash is compiled
into it, so an app changing never relinks `be`. A build that was
not deployed reads the apps staged beside it: `//projects/be3/crates/be-tool-cli:dev` stages every
app's manifest and type module, and the modules and data of the apps with a host component
(`HOST_APPS` in its BUCK) and those `-c be3.apps=NAME,...` names, as be-host's `:dev` takes
them (a program's `modules` entry may be `None`, which stages the manifest alone);
`:terminal-host`, what a development build uploads as a terminal host (projects/be3/guides/terminal.md),
stages every manifest and type module and no module. The tests stage the counter through
`BE_BUNDLE` and install every editor's manifest. `:native`, `be` alone as a deploy ships it,
finds none built here. A deployed `be` ships alone, so it reads its release's apps: the
web bundle a deploy publishes at `data/BUILD/web/` on the mirror (projects/be3/guides/hosting.md,
Deploying), staged as be-host stages them, served to be-host-staged's discovery
through `use_assets` (a reader in place of the bundle beside the executable, as
Android's assets are). Serving it downloads nothing (`be` reads its own `build-info.json`,
never the release's), so a command that needs no block type fetches nothing; the first that
names a type reads `apps.json` and the manifests, and the first that reads a block's content
starts the type modules (`Tracker::types`, every one, since `be sync` asks each type for its
plain form), then a host component's module and libraries only when one runs.

What it trusts is what it shipped with, as be-host trusts the apps it ships
with. The deploy writes the release's `apps` into the `build-info.json` beside
every executable it ships, `be`'s too: the bundle's URL and the SHA-256 of its
`app-hashes.json` (be-host's `app-hashes`, a `bundle_hashes` over its `:apps`,
which the web bundle carries). `be` downloads that list and refuses it unless it
hashes to what its `build-info.json` names, then refuses any file that does not
hash to what the list says, so what the mirror serves later cannot change which
manifests, type modules or apps a deployed `be` reads. Each file is kept in `be`'s
cache (`BE3_CACHE`'s `apps/`) under its hash, downloaded through `HTTPS_PROXY` with the
certificates be-block-client trusts (`tls_config`, which takes `SSL_CERT_FILE`'s); a missing file, a mismatch or a release
with no list fails, naming the file. A terminal host's `be` gets the host's own `apps`
(`Metadata::for_be`). A `be` deployed with `--skip-web` names none, so it reads no block
type and runs no host component, and says so (`be_tool_cli::apps::found` reports what
discovery could not read, once, when a command first needs the apps). A development build's
terminal host gets `:terminal-host`'s files uploaded beside it instead (projects/be3/guides/terminal.md).

## When an app stops

An app that panics stops alone. be-wasm-guest-abi's panic hook hands the
message to the host through `be3_host.host_panic` (a guest's stderr does not
reach the host); every view of the app then shows `CrashNotice` with a Reload
button, and the host shows a toast. A panic in host code working for one app
(inside `Runtime::contain`), a wasm trap, a failed session, a step not
finished within `STEP_TIMEOUT`, and an accessibility tree that is not one
(projects/be3/guides/apps/editor.md, Accessibility) stop that app the same way. A stopped
app describes nothing to the window's tree: its views say why it stopped. Under
a root, the root says so of an app it let go of once it stopped too
(`Embedding::take_stopped`), as the children showing it close.

`be_wasm_panic::contain` is what catches the host's panics, and the one way any thread
catches one: the host's own work for an app (`Runtime::contain`), every guest thread
(`be_wasm_guest_host::thread::spawn`, which runs apps, type modules and sandbox workers) and
in-process guests. While it runs, a panic hook hears the panic as contained
(`be_wasm_panic::containing`), so a guest's panic is that guest's failure and never the whole
host's crash screen or last-panic.txt. In be-host its panic hook (`panic_guard::install`,
through `be_wasm_panic::set_hook`) logs a contained panic with its backtrace. In a process
without that hook, such as a test's, `contain` logs a contained panic as one line and does
not use the hook that was there before. With RUST_BACKTRACE set, that earlier hook would
symbolize the whole debug test binary for every expected panic, which takes most of a second
of CPU and hundreds of MB, and tests running side by side ran out of memory.

Stopping drops the backend, which interrupts the guest: the host terminates
its isolates (`terminate_execution`), so every thread stops at its next loop
or call, including one blocked in `memory.atomic.wait`; in the browser the worker and
its threads' workers are terminated. Every such stop goes through
`Runtime::crashed` then `Runtime::stopped`; the Apps debug window's Crash and
Kill buttons try both paths.

`Frame::stopped` is how a view says it will draw nothing more (closed, or
failed with the panic); the host shows the error in its place with a restart.

A restart (the Reload button, `restart_app`, or a new gpu) stops the app and
starts its module afresh in the same `Runtime` (`Runtime::restart`): its
instances and their views stay, and the new run is sent their content, blocks,
keyboard focus and children's statuses again (`Instances::reopen`). Each content link stays
attached to its replica across it, so the new run's `Resend` reaches the replica, which
answers it with a snapshot; a link is unattached only once it detached, so the replica never
holds an editor whose link would attach it again and send nothing. The host
keeps what one run said and was told in a `Run` (be-sdk-app-host) per app, and
`Run::restart` says what goes: the old run's session, queued calls, held
answers, its layout and kept frames, presents and frames in flight, what its
docks declared, and each view's accessibility tree and actions, whose pane stays, empty, until
the new run describes the view. The new run is told the fonts, whether to
describe and the UTC offset again once it runs (`Run::tell`). The frame held
for children and the presenter's textures go with the host's own state.
