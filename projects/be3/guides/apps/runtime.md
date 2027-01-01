# How the host runs apps

## Discovery and staging

The build stages every `be-app-*` crate beside be-host: its module built for
`wasm32-wasip1`, single-threaded (projects/be3/decisions/guests_are_single_threaded.md), with the app profile (apps link wgpu with only its `custom`
backend, and a pure guest links no wgpu), its type module, its worker modules under
`workers/<app id>/` (projects/be3/guides/adding_an_app.md, Workers) and the shared libraries
(projects/be3/guides/app_libraries.md), only as `.wasm`: the host compiles each module as
it loads. `english.dictionary` is what they all look words up in, and `apps.json` lists them, each with its
manifest's text, and `library-imports.txt` the names the staged modules
import from libraries. They sit beside the executable natively, in the APK's assets on Android and
at the bundle root in the browser. The host reads the native ones by path (be-host-shipped) and
knows nothing of what they are: be-root finds the apps among them (be-sdk-root's `staged`), as
be-host-staged does for `be`
(projects/be3/decisions/a_guest_spawns_modules_it_holds.md).

## Backends

A root runs every app, an instance it spawns through the sandbox (below). Neither side polls:
everything an app says wakes the host, in order, and the reverse.

Natively a guest runs through `projects/be3/crates/be-wasm-host`, which embeds V8 (the
rusty_v8 `v8` crate) and runs every wasm guest outside the browser: apps,
type modules and the wasm app tests. V8 compiles a module when
it loads (Liftoff, then TurboFan on hot code); each module's bytes are
compiled once per process and shared between isolates as a
`v8::CompiledWasmModule`. Libraries are trimmed as they load to the exports
the staged modules import (`library-imports.txt`) and those the module that links them does, since V8 wraps
every export of an instance. What TurboFan optimised is kept in a code cache
(`be-wasm-host/src/cache.rs`) under the data directory's `code-cache/`, where a
new build of the host takes the unchanged modules' from the last one's and removes
the rest; tests run on Liftoff alone (`BE3_V8_FLAGS`, below) and read none. Each guest is
single-threaded (projects/be3/decisions/guests_are_single_threaded.md) and has an isolate of
its own (a `v8::SharedIsolate`, locked by the thread that runs it):

- **Imports.** The gpu imports are the component model's canonical ABI
  (be-wasm-canonical), generated from be-wasm-gpu-abi's WIT, and so are those every
  guest has, from be-wasm-guest-abi's; both are V8 fast-API calls,
  reached from wasm code with no JavaScript between
  (`--wasm-unsafe-fast-api-wrapper`). A result that holds a string or a list
  is written by an ordinary call after it, since that calls the guest's
  `cabi_realloc` (`owing.rs`). A fast call may not ask V8 where the
  memory is, so it reads the memory's backing store, which stays where it was
  made: be-wasm-host turns on V8's trap handler, under which a wasm32 memory
  is reserved in full with guard regions and only ever grows in place
  (`engine::memories_stay_put`). That costs about 10 GiB of address space
  per memory, every guest's and worker's, so be-wasm-host turns it on only in
  a process that can reserve 4 TiB (`ROOM`), which it tries once as V8
  starts (`has_room`): not under an arm64 Linux vendor kernel built with
  39-bit addresses (512 GiB), as the PineNote's may be. V8 has none on
  Android at all (`V8_TRAP_HANDLER_SUPPORTED`). Where the trap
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
  answers (`wasi::define_pure`; projects/be3/guides/app_libraries.md, Pure guests), and one that
  imports more does not start. The app host has no fuel and no
  canonical NaNs.
- **The sandbox.** `be_wasm_host::sandbox` is the native half of the sandbox
  API. `spawn` starts an `Instance` of a `Source`, on a thread and isolate of its own, with a
  memory capped at its `Config::memory_limit`; an `Instance` is a `Worker` over that thread's
  channel, and dropping it terminates its isolate. A source is a file shipped with the host, read
  by the instance's thread, or a module `compile` compiled from bytes on a thread of its own, once
  per process for the same bytes (by SHA-256, held while anything holds the `Module`, never in the
  code cache). Either way the libraries the module links are read from the shipped files
  (`Config::shipped`). With `Config::pure` the instance is a pure guest; otherwise it has WASI and,
  unless its `Config::display` gives it the host's device, no display (its gpu calls fail). An
  instance with a display keeps what each of its surfaces
  presented last (`Instance::surface`) until the app lets that surface go, which the gpu host
  reports with what it presented (`Produced::released`). A be-sdk app lets go of each screen
  surface its new layout drops (`Surfaces::place`); another guest, only of those it drops
  itself. An app run as `Presenting` reports what it presented
  each step (`PresentedTexture`). A type module runs as a plain `App`, which presents nothing.

  `projects/be3/crates/be-wasm-sandbox-host` serves it to a guest as `be3:sandbox`
  (`projects/be3/crates/be-wasm-sandbox-api`), whose `instance` constructor takes a module the
  guest holds: one it compiled, or one it was given by a name
  (projects/be3/decisions/a_guest_spawns_modules_it_holds.md). There is one `Server`, whichever
  guest it serves, made from what that guest holds (`Holds`): the modules it may name, how many
  instances it may have and how much memory they may hold together, and what it may grant them, the
  same or narrower. A host gives the root its `Holds` (be-host-root's `root_holds`): every shipped file by
  its path, the network, sound on the device's output, timers, the display, the platform's
  extensions, and directories under `granted` in its data directory. An instance granted the
  sandbox (`Grant::Sandbox`) is served a `Server` of its own at its own end, where its capabilities
  are (below), made from what it was granted; its instances and their memory come out of its
  spawner's. be-sdk-root grants every app it embeds its workers
  (projects/be3/guides/adding_an_app.md, Workers) and the block stack the type modules. What a
  guest compiled stays until it stops, as all plugins are trusted for now. A worker
  is granted no display: it computes and sends its result back as bytes, which the app uploads
  itself, so on the web, where each worker would need a device of its own, it needs none. One
  instance may serve another of the same spawner (`Grant::Sibling`, given while both run): every
  call the other makes under its `Held`, but those the host answers, crosses straight between their
  threads or workers (`be_wasm_guest_host::pipe`, routed by be-wasm-capabilities-host's
  `siblings`), and the spawner sees only what is under way there, which counts in its `settled` and
  `awaited`. What an
  instance the root spawned with the display presented, the root names in its layer list as
  `Surface::Screen { instance, surface }`, `instance` being the op of its
  `instance` resource, and `Root::surface` answers the texture for it, which
  never leaves the GPU. `files(name)` preopens a directory within the spawner's own (made if need
  be) as `/data` (`Host::with_files`); `net`, `timers` and `audio` are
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
  reaches the spawner's `Worker` as `Event::Ran`, which counts as no step in flight. A step a
  guest woke itself for its thread runs the same way; one straight after a step on the spawner's
  frames is in flight as that was (`Produced::follows`). An instance granted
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
  interfaces an instance was granted (`capabilities::Interface`), the sandbox among them
  (`granted_interface`). As each step ends it writes what they are doing for the spawner's
  thread: `Instance::unsettled` holds while one has work left (a type module or a worker mid-step), and
  `Instance::granted_holds` counts what they hold. A spawner that counts an instance's work
  as its own waits on `instance.settled`, answered once the instance has nothing left to do; one that must
  only know that what was sent so far arrived, by itself or by a sibling, waits on
  `instance.taken_in`, which work the instance goes on with on its own does not hold up.
  `timers` sleep on the server's `Clock` (be-wasm-host's `clock.rs`), the host's frame clock,
  which the instance's WASI monotonic clock reads too: it follows the monotonic clock until the
  host holds it (`Server::hold_clock`, be-wasm-root-host's `Root::hold_clock`), as be-host does
  each frame while drive's clock is stopped, so a sleep fires only as the frame clock reaches it
  (`Clock::hold` fires those it reached before it returns), and the host reads when each pending
  sleep falls due (`Server::pending_sleeps`). On the web the page posts where it holds the clock
  to each instance's worker (a `clock` message), whose `wasi.js` and shim follow it,
  best-effort.
  `Capable` answers through be-wasm-capabilities-host's `Serving`, which the web shares: there
  a granted instance's worker answers its own calls
  (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
  be-wasm-capabilities-shim, which the `program` rule binds beside every bundle with a
  `bindgen` list, routes the frames `guest.js` hands it, with `setTimeout` as its timers, and
  asks `guest.js` for the steps that deliver what it answered, which the worker reports as
  `ran`. Its network is the browser's WebSockets and `fetch`: a socket's handshake carries no
  header the guest gives, the headers the browser sets itself are dropped from a request, one it
  refuses fails it as `invalid`, and `cookies` sends the page's for the URL's origin. Files granted on the web are a
  directory of the origin private file system (`Holds::files` names where they are
  kept), which a files.js worker started beside the instance answers as its `/data`. The web
  grants everything but a platform extension, which it offers none of yet. An extension
  a host offers nothing of is granted as nothing, natively too (be-host-grants'
  `platform_grant::platform`): the app runs without it, its calls of it refused as not offered. A guest granted
  the sandbox is served it where its capabilities are, on the web in its worker, which spawns its
  children as nested workers (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md).
  The root's directories on be-host's page are kept under `/be-host/granted`. The block stack's instance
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
  (`Executor::ask_if_owed`). It reaches that state through be-host-stack's
  `instance::Core`, since be-host-stack cannot link be-host-core, and
  projects/be3/crates/be-host-stack-instance hands it be-host-core's `instance::InstanceCore`. `be3:root`
  shares `be3:stack`'s `types`. The input remapper runs on
  `be_wasm_host::sandbox` (projects/be3/guides/desktop/login_session.md, Input remaps). In
  the browser the same `Server` runs on be-wasm-sandbox-host's `web`
  half: each instance is a web worker of its own (`WebGuest`). A shipped module is
  fetched, compiled and linked in that worker, from its URL, by be-host's `web/app.js`, or
  `web/worker.js`, which opens no gpu device, for one that does not draw. A module from
  bytes is compiled where its spawner's sandbox is served, on the page for the root's
  and in its worker for any other's, with `WebAssembly.compile` (once per thread for
  the same bytes, by the SHA-256 `crypto.subtle` takes, while anything holds
  the `Module`), with its memory imported as natively
  (`be_wasm_dylink::importing_memory`, which both share); a pure guest that
  imports anything else but its transport is refused. The rewrite runs there too,
  synchronously, in one pass over the bytes. Each instance of it is a worker its
  spawner's thread posts the compiled `WebAssembly.Module` to (`Code::Compiled`),
  with the limits of its memory. A worker makes the memory a module imports, that one's or a
  linked app's, capped at the instance's `memory_limit` (`guest.js`'s `capped`). A shipped pure
  guest defines its own, so the worker stops it once a step leaves it past its limit
  (`checkMemory`, projects/be3/decisions/a_guest_spawns_modules_it_holds.md).
- **The root guest.** `projects/be3/crates/be-wasm-root-host`'s `Root` runs a root guest
  (projects/be3/plans/host_as_platform_adapter.md, The root guest) on the calling thread,
  stepping a `be_wasm_host::App` inline rather than on a thread of its own. A step of the
  root's that lasts `STEP_TIMEOUT` is interrupted, which stops the root.
  `Root::frame` starts the root's `frames.frame` op (`be3:root`,
  `projects/be3/crates/be-wasm-root-api`) and steps the root until it answers; while the
  frame is unanswered (pending) it serves the root's calls (the sandbox, and
  `host.deadline`, held until the frame's deadline passes and answered at once
  outside a frame or after it) and waits on a bell
  that the root's instances, compiles and own wakes ring, giving up on a root
  that keeps waking itself (`STEPS` steps) or waits for its patience (`STEP_TIMEOUT`) past the
  deadline, and drawing late the frame of one whose steps are only slow.
  `Root::input` starts the root's `input.deliver` op with the window's input,
  in the window's physical pixels with their scale to the root's point, which the
  root reads them in (`Root::input` in be-sdk-root), each with the frame clock's time it was sampled at when the platform said
  (be-lib-ui-types' `Timed`s in `input::encode`, since be-wasm crates use only
  be-wasm ones), which the root takes in with the frame being drawn (on the page, at
  its next resume), or else ahead of the next frame, so it routes by the
  layers it drew last; the host does not await the answer, which the root
  gives once it has routed. `Root::drag_files` (`input.drag-files`) hands it
  files dragged over the window from outside it, in order with that input,
  which it carries over the views as it does what an editor drags
  (`Embedding::carried`; projects/be3/guides/apps/host_services.md):
  a dropped file goes by an id the host keeps it under, never its bytes. The
  root reads it a chunk at a time (`host.read-dropped`, which the host reads
  off the frame's thread) into the stack (`stack.store-dropped`), which seals
  it as a part of the block of the editor it was dropped on, held by that
  block's open replica; the editor then hears it as a `be3/stored-files` clip
  (be-sdk's `StoredFile`) and makes a block of the part (`Blob::stored`). A
  file picked for an editor (`Host::pick_file`) goes the same way: the host
  keeps what its platform picked by an id (`host.pick-file`), and the root
  streams it into the block of the editor that picked it, or of its nearest
  placer for an editor of no block, before answering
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
  `Root::on_wake` tells the host whenever the bell rings but while a frame is
  drawn, whose end rings for what is left to step the root for, so a host that
  draws on demand draws for both and counts as busy only while one is owed.
  The bell rings for what the root is to be stepped with, and each step of its
  is a frame of the window's, so what the root is told and shows nothing of
  costs a frame: tell it with a call that wants no answer (`fn f(..);` in an
  interface), and ask only while something reads the answer. An instance's step
  that sends the root nothing rings it only while someone waits for the
  instance to be done: the root itself (`Instance::settled`, `taken_in`), or a
  driver, which be-host says (`Root::hear_apps_out`). That is so natively only:
  on the page such a step, and what crosses between two instances, still wakes
  it.
  What be-root's own state wants of a frame it asks for with `Redraw::ask`,
  which during a frame makes that frame's `next` at once: most of it is read
  only as a frame begins.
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
  since the rows change every frame (`Root::show_memory_history`).
  `host.performance-report` answers how the host's last frames went, as text to copy
  (projects/be3/guides/performance.md, The performance report). The session's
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
  sign-in in progress, why one failed (for its dialog alone) and why opening or removing one did; the organizations and the invitation
  opened; whether the person is choosing a session, the sessions and profiles,
  and the block of the session it shows). `host.core`, a `host-view`, is what
  only the host knows: its failure, its About and whether it closes
  (`Root::show_core`). One call of the instance, `ask-core(core-command)`, takes
  a case per request of a stack's area (restoring or discarding unsent changes;
  opening, forgetting and adding accounts; listing, opening, creating and
  joining organizations; the invitations, members and agents; contacts, share
  links and leaving a block; switching account and organization, which ask
  nothing: the stack that stops keeps all that was done
  (projects/be3/guides/blocks/host.md, "Stopping");
  recovery, unlocking and pairing; sessions and profiles), and
  `host.ask-host(host-command)` takes the host's own (the theme, restarting,
  closing, the inspector; `Root::take_host_commands`). Closing goes through the root: the host asked to close
  (its window's close, a login session's log out) tells the root (`host.close-asked`,
  `Root::ask_close`) and stays open; the root waits for its apps to take in the input it was handed
  and to send what they hold back (`be_sdk_root::input_taken`), and for the stack it reaches to take in what they sent it
  (`Stack::taken_in`), and closes the host (`host-command.close`) once `saving` says all is
  saved. After a second (`CLOSE_WAIT`) it has the window raised (`host-command.raise`), as it may
  be minimised, and asks the person to discard what is not: it closes the host all the same, as
  its menu's Close does, or says the person stays (`host-command.stay-open`), which ends what the host closed for, such as a restart. Where the
  system stops the host (SIGTERM, SIGHUP, Ctrl-C, the end of the Windows session; `Program::stopped`), nobody is
  left to answer: the root, told so (`close-asked.stopping`), closes the host once everything is
  saved, and the host closes by itself once the time the system leaves it is over (`left`), whatever is still unsaved. `saving.losing` counts what deleting this
  device's copy of the blocks would lose, which the root's failure card says. `host.open-page` opens a
  page in the person's browser with the host's own capability, as an app's link
  (`Root::take_pages`); the stack's instance hands the pages it asks to open over through
  `be3:stack`'s `sign-in-pages`, which a root reaching the stack through it opens with
  `host.open-page`, but for a host that opens a page only within a press
  (`opens-pages-only-in-a-press`, the web's page), where the person presses Open browser
  instead, and a login session's (`host-view.login-session`), which has no browser of the
  person's: its sign-in shows the link and code. The
  settings for the device itself reach the host through the root as plain configuration
  (`host.configure-displays`, `host.configure-input`), and its changes to the displays come back
  so (`host.display-changes`; projects/be3/guides/blocks/workspaces.md, "Settings for the device
  itself").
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
  time zone (`utc-offset`, seconds east of UTC), what it says of the device (`device`), and its windows
  (`windows`: the host's own first, then each the root opened, by its id, with its size in points, its pixels per
  point and its safe area, how far in from each side it is kept clear), which a root lays its
  surfaces out in, resizing them as they change (projects/be3/guides/beui/core.md, Insets).
  A root opens windows of its own beside the host's (be-sdk-root's `OpenedWindows`): it asks
  with be-lib-ui-types' `WindowRequest`s (`frame-done.window-requests`, in their encoding),
  names each window by the id it chose in its layer list and input, and hears what came of
  them as `WindowReport`s (`frame-request.reports`). be-host shows each as a beui `Window` of
  its document, drawing that window's layers (`src/root/window.rs`), so beui hosts it as it
  hosts windows on the platform: a window of its own where the platform opens them, an overlay
  in the host's window under winit. It closes again at once, reporting `Closed`, a window asked
  open by the host's own id or by one open already, and on the page every one.
  Where the platform shows windows on displays, `frame-request.displays` lists them, the host's
  own window's first, each with its place on the desktop, its size and scale, and the
  `HostPlacement` that opens a window filling it. be-root opens one on each display but the first
  and lays all of them out as one space
  (projects/be3/decisions/the_displays_are_one_space_with_one_router.md); files dragged from
  outside name the window they are over.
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
  that device (`be_wasm_host::Host::drawing`, as an app is, or
  `Host::with_display`, which gives a pure guest the gpu); its
  layer list names each as `Surface::Root(id)`, and `Root::own_surface`
  answers the texture it presented last, kept from each frame's presents and
  releases, so a surface configured afresh shows its last frame until it is
  presented again. be-host runs a root
  (`projects/be3/crates/be-host/src/root.rs`), be-root, a file shipped with it: the module is loaded as an app's is,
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
  with the background the root asks of each window (`asked-of-window.background`) where the root
  draws nothing: be-root's is its theme's, and the host, which knows no theme, keeps the last its
  own window had for its next start (`Kept::Background`). A window
  with no GPU renderer (`BEUI_RENDERER=none`, as host tests run) has no
  device to give: be-host tells the root it does not draw (`host.draws`), the
  root and every app it spawns (`surface-spec.render` false) get none, and
  each layer is shown by its painting alone. An app told not to render still
  presents each frame it painted, so its host knows what each
  screen shows and which still load; what the
  frame asks of the window is beui's window requests (through
  `ctx.text_input()`, `ctx.cursor()` and `ctx.windows()`), set after the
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
  directory and state, the displays, input, the
  lock and power, and under `--desktop` the desktop's OS services, `Platform::start_platform`, the host's frame begun before the
  root's for its clock), so it runs as a login session too, and fills `host.core`
  with its failure and About alone: it knows of no block, account or session. It tells the root
  the device it runs on (`host.device`), and hands it unread what it was started with that it
  does not know itself (`host.arguments`, on the page its query, and `host.secret`), which
  be-root reads (`guest/arguments.rs`). A
  root that stops closes the window and be-host exits saying why. Every
  host stages be-root, and Android runs it as natively, and the web page always
  (projects/be3/guides/running/web.md). The host test
  `shows_its_onboarding` runs it with no workspace, filling
  be-host's window, and
  `shows_its_signed_in_block_stack` with the dev workspace
  too, where it paints the session's view, the workspace app's frame, under the root's menu. What a host owes any root (its windows, its own
  surface and its apps' pixels, the cursor it asks for, a tree that is not one) the host tests check on
  be-wasm-root-testing, a root that draws no UI and does what a test asks of it by key (its
  `KEYS`), staged as an app; the app it shows is be-wasm-painter-testing. be-wasm-root-host's tests run that root natively, and in Chromium
  `//projects/be3/crates/be-wasm-root-web-testing:web-test` does, which also serves a guest on
  the page the sandbox for modules from bytes. A new op of `be3:root` lands in be-root with its
  test; be-wasm-root-testing grows only what a check of the host needs. That page is the crate's
  `:web-module`, a program-role module through wasm-bindgen, and reads
  be-wasm-root-testing's constants as a library: only that crate's modules,
  built with its `module` feature, export a guest's entry points, so the page
  links none. The page runs `:gpuless-module`, which imports no gpu (the
  `paints` feature draws the root's own surface), so it starts as a pure guest,
  any number a page; a root that imports more is linked through the app.js
  beside it, one at a time.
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
  - the root grants the app an `editor-N` the instance serves (`be3:sandbox`'s
    `Grant::Sibling`), and `open-editor` has the instance serve the editor over it
    (be-host-blocks' `ServedApp`, one be-sdk-app-host `EditorWire` an editor);
  - the root makes the editor in the app (`Wire::open`), which reads the rest over the grant
    (projects/be3/crates/be-sdk-api/PROTOCOL.md, An editor's content). No frame of it reaches the
    root;
  - closing it, the root lets go of its place at once and takes the grant back once the app
    answered, on which the instance drops what it held for the editor. Until then the root tells
    its host something is unsaved (`FrameDone::unsaved`), so quitting asks the root, which waits
    (`be_sdk_root::closes_answered`), then on the stack's instance, and once that takes a while says
    for what, with a way to close anyway. After half a minute the root gives up on the close and takes the grant back; a
    toast says the app's last changes may be lost, as when it stops without answering;
  - what the root shows of an editor's children and what it saw of them the instance tells
    the editor (`show-children`, `tell-placer`;
    projects/be3/guides/apps/children.md, Under a root).

  The grants of an instance that stops end with it, so its editors detach from their blocks'
  replicas as closed ones do. An app that breaks the protocol on an editor's grant the stack's
  instance serves no more and names in `editor-asks`' `broken`, and the root stops it.

  What else an app asks of a host the root refuses (`Wire::refuse_unserved`: block calls,
  host services, the network, the shell but `tell`), and it restarts nothing.
  Once an app runs it is told the fonts `Spawn::fonts` carries, those
  `host.fonts` gave the root, and UTC as its offset (`Run::tell`).
  `Embedding::wants` is what its apps want of the root's frames, which a root
  answers as `frame-done`'s `next` and `owes` (`Embedding::owes` words it): an app starting or shutting
  down owes its hello or its going and wants a frame by `FRAME_TIMEOUT`; one
  that runs and draws owes a frame due or in flight, and wants one at once
  while one is due or it animates, or when its pacing says; one with no
  surface or that closed wants and owes nothing. A `FrameNeeded` heard later
  in the same step, after the frame was done, is not in `frame-done`: be-root
  compares `Embedding::wants` after every step but those of a frame it draws
  with what its apps wanted when its last frame was done, and wakes its host
  when they want a frame sooner or owe one (`Root::stepped`), else the host
  sleeps with the frame owed. The wake asks for a frame at once, even when the
  sooner frame is due later. be-root
  (projects/be3/decisions/the_real_root_is_its_own_crate_not_the_testing_root.md) is the root be-host
  runs by default, filling
  the window it is told of: the lock card and the host's panels its session places (the
  Performance panel with its memory graph) as a person sees them, the toasts and the slow save's toast,
  the question of keeping display settings, the block stack's onboarding and its dialogs, which
  a menu at the window's top right opens, its entries
  following `core-view`'s organization, role and status fields; its own tests run it
  on be-wasm-root-host with a stand-in device and no stack. A root is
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
- **Traps.** A trap's backtrace is V8's stack (`--stack-trace-limit=100`), in a release build with
  the functions named from the module's compressed names (be-wasm-dylink's `names`,
  projects/be3/decisions/shipped_bundle_size_settings.md);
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
root placed. While the layers a frame lists are in the order they were in, it redraws only where
one came, went, moved or has another texture, or where a present said its surface changed
(`changed_area`), so an app's frame or a menu that opens recomposites its own layer and not the
whole window.

A layer with an `effect` is a slab of it cut into the panes it lists, drawn over whatever lies under it in the
list (projects/be3/decisions/the_host_draws_the_glass_under_a_view_which_only_says_where_it_is.md). The list
carries the effect's name and each pane's parameters, bytes only the view and the effect's renderer read, and the
plain colour to show where the effect is not drawn. The host tells its root whether it draws effects, and whether only
in software (`HostEffects`). Glass (be-lib-glass-look) is the only one yet. While a window has a slab of glass, its
layers are drawn bottom first into a picture (`Glazed`), be-lib-glass drawing each slab over what is there. A slab none of which shows, as a sheet's before it rises, has nothing encoded, and no picture is made or kept while no other shows (`Cut::shows`). A slab shows a few points
past its panes, where the sides that face the middle of the window are seen (`Eye::sees`), so its damage has room for them. Glass reads
nothing further from a pixel than `be_lib_glass::REACH`, so what changed under a slab redraws the slab within that
(`through_glass`), but for the insides of plates, and panes that came, went or changed redraw themselves and as
much around them (`changed_glass`). A slab that comes or goes, or starts or stops being glass, moves those over it nearer or further, which are
redrawn whole; so is one whose most frost changes. One that is but the edge of a page
sliding over another (`GlassLook::only`) moves none: only the strip its bevel and its side show in is drawn, and slabs over it take it for the page. The picture's copy keeps what lies under the topmost slab, and once a few frames in a row changed neither, that with the slab
(`Kept`, `Changed`): a list scrolled on a sheet draws the list alone, and a sheet that moves over a still page its glass and what is on it. `Glazier` makes the pipelines on a thread of their own when the first slab is seen,
plain colours showing until they are ready, and lends all windows one picture and its copy, some 9 bytes a pixel, which hold what they keep until another window draws into them, let
go of once no window that is shown lists a slab.

The root lists the panes of its dock (`Children::docked_layers`), a slab for each of the document's layers and one more
for the panes a layer draws over a view it has already placed (a phone's bar over its page), only where
the host draws effects and the person's `glass` display setting has it (`settings::effect`): Automatic leaves out software rendering.
It offers the same to its apps' views where they lie over others and are layers of their own: to the bars of joined docks, which take it only over the page of a dock that shows one tab at a time (`DockBarSurface`), and to all that a view anchors
(`screen-request.effects`), but not to a page, a child placed in one or a preview, which are solid. What an app's picture lies on comes with
the picture (`presented-frame.effects`), is held by its surface (`State::slabs`), and is listed right under its layer (`Embedded::lying`).
The E-paper theme has none. The web offers none, nor does a graphics device that gives a fragment shader fewer than two
storage buffers (some of Android's that only have GLES), and the setting isn't shown there. What is laid out is
the same with glass or without. be-lib-glass's tests draw on lavapipe; a painting of the window shows each pane as a
flat fill.

On the web each layer shows in a canvas of its own (projects/be3/guides/running/web.md, A root on the page). The
window's input goes to the root, which routes it between surfaces over the list's hit test
(be-sdk-root's `Windows`; projects/be3/guides/beui_keyboard.md, One input path).

A frame of the root costs by what changed, not by how many apps it shows. `Children::settle`, the
session's layers and the encoded list are made again only once something they go by was marked
(be-sdk-root's `changes`: `changed()`, and `Kept<T>` for what is made from it). Whatever newly
changes a placement, a screen, a dock, a window or anything else a settle or a layer reads
must mark it; what they never read (a picture, an app asking for a frame) must not. What holds such
a thing (`Marked<T>`: an app's state, what an editor shows) marks it on `borrow_mut`, and `quietly`
borrows it for what marks by itself or changes nothing they read. An accessibility tree says which
surface it describes (`changes::described`), and `Embedding::describe` looks at that one alone while
the layers stand.

A missed mark is silent: what shows is stale until something else marks. The host tests find one only
at rest (projects/be3/guides/testing_a_gui.md). After touching what settles or layers read, have the root
make everything each frame and stop where that differs, in a change you don't commit, and run the host
tests with it: where `Children::settle` finds that it `stands`, go on instead of returning, with a flag
set until its end, and panic in `changed()` (`#[track_caller]` names who marked) and where a placer
would be told anew while the flag is set; where `Embedding::drew` and be-root's `Session::layers` stand,
make them again and assert they are equal; in `Embedding::describe`, graft the surface that would be
passed over and assert that it sends no nodes and the same root and focus.

Asking each app in use for its frame, and what it wants of the next, still goes over them all.

## Frames and pacing

An app draws only when the host asks for a frame. When something changes what
it shows, it says a frame is needed and waits, so a burst of input is drawn as
one frame. Its last frame says how long it wants to wait before the next; the
host holds that until due and asks once in its own frame, so an animating
editor draws once per host frame and an editor not on screen is asked for
nothing.

An editor kept open that nothing shows (a hidden dock tab's) is told so
(`EditorShown::hidden`, a view's `ShownView::hidden`). News still reaches it, so
its tab's title and its dock stay right, but it paints nothing and what it asks
of the clock is dropped (`Panes::run`); its first frame once shown again paints
what it owes. A beui view's timers wait and its animations finish
(`pause_while`, given by be-sdk-beui's `ViewWindow`), since one app's clock
serves every editor it holds and a shown one would run a hidden one's.

Each step reports what it took (`StepTime`), which the performance report and
`drive frames` count by app: its CPU time, its wall time and the core it ended
on, and apart, of those, its gpu calls (the time inside every gpu import
except those that only record into a pass or bundle, such as draws, which are
left untimed since the clock costs more than they do and count in the step;
`be_wasm_gpu_host::only_records`) and submits.

What a frame waits on runs before the rest (be-wasm-thread-priority): the window's thread, which steps
the root, and the threads of guests that draw keep what the system gave the app, and each other
thread says as it starts that it is `normal`, or `background` where nobody waits for it. A new
thread takes after the one that starts it, so one that says nothing runs beside the frames. Android
is told which the first are and how long each frame worked (projects/be3/guides/beui/platforms.md,
The threads a frame works on).

### When the host asks

The request leaves as soon as the frame's input is delivered when the host has nothing to lay
out (so the editor draws while the host finishes), and otherwise after the host's layout, at
`settle`. An app is asked at most once per host frame (`Pacing::ask`). A child whose placer
draws in this frame is held until the placer's layout commit lands, so it is asked once, at its
new place; `pacing::held_behind` breaks a cycle of two apps placing each other. Input the host
routes always brings a request: whatever the app answers with a frame (input, an action, a
change it shows) goes through `Run::send_for_frame`, which asks for one if it sends anything,
and the rest through `Run::queue`; both hold it until the session runs. The input of one delivery
leaves together (`Embedded::send_input`), as each send an app takes in by itself is a step of its
own: two fingers' moves, or a mouse's move and its wheel. What the person did (`AppInput`: input
and the actions they ran) comes with a frame however a host sends it: `Run::queue` asks for
one for it too (`AppCall::comes_with_frame`), so an app asks for none of its own for it
(be-sdk's `Delivery::comes_with_frame`, in `Runtime::step`). For what it reads from a watch, an
editor's events among it, the app asks (`frame-needed`). One the root hears before the app has
laid out the frame in flight was said before the app began that frame, which meets it
(`Pacing::app_needs`), so no empty frame follows; so every draw is answered with a `laid-out`,
even an empty one.

An app asks in the step that took the news in: waking an editor within a step marks it, and the
step sees to every mark as it ends (`Screens::end_step`), so only what is marked between steps
wakes the app for one. A change an editor makes itself in a frame wakes nothing if its readers
follow it there, as a text's do (`LiveText`).

So a key in a text takes eight steps of it: two take in the input, two lay out and paint it, one
hears that the stack took its edits in (`replica.send`'s answers, which let it send more and
which settle waits for, so they are not held as `Wire::acks` holds those nothing waits for),
one takes in that the edit was saved, and two are the frame that asks for. That frame presents
nothing, but only a frame takes news into an editor's signals, so the app cannot know before it.

An app that was told nothing and asked for nothing takes no step however many frames the window
draws; one that is told something takes a frame whether or not it changed what it shows, as
only the app knows, and a root that waits for its apps to settle has only the frame to wait
for. So what keeps an idle app still is telling it nothing: a watch is held only while what it
answers is shown, above all one that changes with every edit saved (a listing's `sizes`, a
block's `history`; be-host-tests'
`a_key_below_a_texts_title_wakes_neither_the_files_nor_the_workspace`). A hover is drawn in the
frame the pointer moved in and nothing follows it (be-host-tests'
`a_hover_in_the_add_menu_is_drawn_in_the_frame_the_pointer_moves`).

The pacing is be-sdk-app-host's (`be_sdk_app_host::pacing`), so any host of the
protocol paces as be-host does: `Pacing` decides when one app is asked and what
its answers count for, `FrameClock` keeps the deadline and settles against it,
and `held_behind` orders placers before their children. be-sdk-root keeps
what it decides from (which apps are asked, their placers) and sends
the `Draw` itself.

Input reaches an app on its own stream, apart from the screens it is given, so
input aimed at a screen the host just took back can follow the screens that
dropped it: the app ignores it (`be_sdk::session::ClientSession`), and refuses
input for a screen it was never given.

### An app whose pictures don't fit

A frame of the root waits, until its deadline, for the picture it asks an app for. A picture that
comes later shows in the next frame, which then asks for the one after once that came. An app whose
pictures take about that long would make some and miss others, so what it scrolls would stand still
in one refresh and leap in the next. So once three of the last 16 came too late, each frame shows the
picture asked for in the frame before, as soon as it is in, asks for the next, with the newest input,
and goes on without waiting for that (`Pacing::shows_earlier`,
projects/be3/decisions/an_app_that_does_not_fit_shows_a_steady_refresh_late.md). Each picture is then
one refresh late, and there is one a refresh.

It is decided for each app alone, so a slow page delays no other's. Only rest ends it: a frame that
finds nothing asked for in the frame before, as after a scroll or between keys, when nobody sees the
change. An app that never rests, such as a game or a video, stays a refresh late even once its
pictures would fit: a native root hears what an app sent between two frames only as the next begins,
so it can't tell. What it missed is kept over a rest on purpose, so a slow app goes back to it after one
more miss, not three.

A picture that comes in its own frame all the same, as that waits for another app or runs another
pass, shows in it: the host shows what an app presented as soon as it took it, whatever the root has
heard. The next frame then has nothing left to show, so it waits for its own picture too, and the app
stands still for a refresh if that comes too late (`Pacing::frame_ended`).

While a pen's tip is down on an app, that app is waited for as one that fits is, so its ink is never a
frame later for this. Only a pen's is: what a finger or the mouse draws on a late app shows one
refresh later, as does a key typed while the app animates. Ink and a page that one app draws are one
picture, so there the page's time is a pen's ink's too. With the clock stopped, or presents taken in
late (`drive present late`), nothing of this happens.

The performance report counts the frames that a picture an app owed did not come for: it was asked for,
or was to be once the app took in its input, and none came since the frame before
(`FrameDone::went_without`). A steady refresh of delay isn't counted, nor said.

### What an opening editor shows

An editor's first word is followed by more: its placer's header takes its menu, its dock joins
the placer's, and it draws its tabs and bars in the room those leave. A root's frame waits, until
its deadline as for its apps' frames, for the stack to open an editor in an app that runs
(be-sdk-root's `Opening`): the frame it began in alone, so one that opens slowly does not hold
those after, and wakes the root once it opened. The root asks again those of its apps that an answer
had it tell something, and those another app asked something of meanwhile, a block to open say
(`frame-needed`'s `for-another-app`), up to `FRAME_ROUNDS` times (be-sdk-root's `frame_rounds`).
What else an app needs a frame for, as an edit the stack took in, waits for the next: a round for
each would draw a canvas twice for each move of a pen. What the root draws may itself tell an app
something (`Embedded::retold`): the keyboard goes back to one as what had it closes, and from that
one into the child it was in. The root has those answer in the same frame too and draws it anew, in
the rounds the frame has left (be-root's `frame`). What the apps then ask of the stack and the
host a frame does not wait for, but another pass of the root takes it in while the frame has time
left (be-host's `ROOT_PASSES`). What misses the deadline comes in the next frame, and input never
waits for any of it. Beyond that, what keeps an opening to few rounds is
that an app is told and tells at once what goes together: it opens knowing its settings' blocks
(`opening.settings`), declares a bar with its measured size, says a card with its size
(`view-size.card`), and its first word waits for its content.

### Settling

After laying out, the root sends each app its views' new sizes and places,
asks for a frame where that changed anything, and waits for every answer at
once before painting (be-sdk-root's `settle`, from beui's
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
requests) waits, so host state changes at the same point natively and in the browser. It waits
until the app has sent the `PresentCommit` that follows that layout
(`Laid::presented_by`; the holds are be-sdk-app-host's `holds`, which
be-sdk-root drives: `Holds` and `Shown`), so a child leaves or arrives in the frame whose
painting fills or punches its space: a closed child never shows its hole in
the placer's old painting. The commit's dock messages wait with its children
(`Laid::docks`): which tabs a root shows decides which of the tab bodies it
places are drawn (`docks::resolve`), so the body of a tab switched away from
and the body of the tab switched to change in the same frame. Answers held
after it wait with it, in order. The frame drawn after that layout waits too
(`Holds::waits_for_children`, from the sequence of the last painted present heard
before it, so also when it arrives ahead of its `PresentCommit`): shown at
once, its painting (a stacked dock's bar showing the document opened from the
files) would sit a frame over the children it replaces. It is shown at the
poll that applies them, in the same host frame. Since that painting waits, the
children that only move in the same layout, and the views' sizes (a fit
child's), wait with it rather than change a frame early. A stop or restart
drops a frame held this way. Holding it never lets the app draw into the
texture on screen: a surface that is drawn has two textures (it lets one go
once it is still, and makes it again to be drawn); the app presents only to
answer a `Draw` (`be_sdk::runtime`); the host sends no `Draw` while one is
unanswered, and at most one a pass, after that pass's poll; so the next `Draw`
goes out after the poll that shows the held frame.

A driven host can have its root take presents in late (`drive present late`,
`frame-request.presents-late`): the root holds everything an app sent from its first present on
(`Deferred`) until its next frame, and counts the app as answered once only those are owed. So a
host test reaches the frame between a
layout and its present, as a present that misses its frame's deadline does
(`on_a_phone_a_document_slides_in_and_shows_its_body_and_tools_at_once`).
It can also have it hold one app back (`drive hold APP`, `frame-request.held`): the root keeps
everything the app sends, shows none of its frames and counts it settled, until the hold ends.
While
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
before it reported, the one the app last reported for a view it does not anchor, and be-root's
bottom layer, which has no surface, is filled with the backdrop of the view its session shows
(`Layer::fill`, guest/session.rs's `backdrop`).

A view that reports no backdrop, as the triangle's, shows what is behind it, and as a child that is its
placer's backdrop: where the placer reports one, the root fills the placer's place with it under such a
child (`Stack::bare` in children.rs). So a page sliding over another shows none of it, whatever its app draws.

An app's layout that leaves out a view its host still holds (a dock tab, or a dock bar hidden
with its tab) lets that view's surface go, and the host keeps the view's last frame
(`Shown::keep_left_out` in be-sdk-app-host's `holds`: its placement, textures and painting)
until the app's new frame of it is taken in, so a text's format bar never blanks for a frame
when a tab switch brings it back before its app answers. The kept frame goes when that frame is
taken in, the instance closes, or the app restarts, and only the eight views of an app hidden last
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
together, never one without the other. Natively the same holds of the texture an app
presented: it shows once the root was stepped with the frames that came with it
(`Instance::show_heard`), so what comes after the root's last step of a frame waits for the
next (both keep it in be-wasm-guest-host's `Presents`).

A root keeps the same frames (be-sdk-root's `Embedded`, through its `Run`'s `Shown`): what the
app last painted of each screen of an editor the root still asks a screen of, but no view the
app anchored or window it opened, which may be an earlier surface than the screen's layout's
(`Shown::keep_left_out` takes the frame to keep from its host). It lists each kept frame its
frame does not show as a layer that is not shown (`Embedded::kept_layers`, added by
`Embedding::drew`), and shows a screen shown again from the kept frame (`Embedded::layer`) until
the present that draws it anew is taken in; where that present did not paint the screen, the
kept frame goes back to being what the app last painted of it, until it paints it, so the
screen never leaves the list in between, and is kept again if it is hidden first. The
children placed in a view it left out are kept with its frame and show in it again
(`State::show_left_out`), and what an editor places in a tab of the root's dock shows its last frame as
soon as that dock shows the tab (`Docks::shows_soon`), so a tab switched to or dropped is never empty
until its app answers. A layer list
names a
surface whether it shows it or not, and the host keeps what a surface it names showed after its
app let it go: natively be-host hands the root host the surfaces its frame's list names
(`Root::retain` in be-wasm-root-host, be-wasm-host's `Instance::retain`, which holds a texture
an app let go of until then), and on the page a canvas the list names unshown stays hidden, one
made for it if it has none. So what the apps of a session on its way draw before it shows
(be-root's `guest/arrival.rs`) is there as it does.

An anchored view the app closes leaves the same way (`Shown::place`): the app sends
its screens ahead of the frame's commits, and the host keeps the closed view, showing its last
frame, until the present that follows is taken in. What the view showed may have moved into another of the app's surfaces (a
dragged dock bar settling back into its band), so it is never missing for a frame in between.

### Unseen apps

Where the system may end an app in the background with no further word (Android:
`Lifecycle::Background { may_end: true }`), that is the last moment to keep what a person made, and
no frame comes after it: be-host steps the root and its apps until the root says that the device
holds it all (`host.left`), for a second at most (`Root::leave`). So whatever an app, the root or the stack holds back for a while (view
state, sent every few seconds) must be sent on `Background` by a call the root says that after
(`app.put_away`, `stack::relay_lifecycle`). The stack answers once the device holds what it was given
(`Command::Keep`); uploads go on by themselves.

The block stack stops as the person chooses another account or organization or signs out, and takes
what the apps hold back first: its core counts one more leave (`EditorAsks::leaves`), the root has
the apps put away and answers (`stack.put-away`), and until then, for a second at most, the core
neither stops the stack nor shows what was chosen, as the root would let go of the apps
(be-host-core's `InstanceCore::waits_for_apps`). Closing the window asks the apps the same
(`be_sdk_root::input_taken`).

### Events for the host

What an instance asks of its host one way (to leave its frame, move its view, open a
block, its focus, the child it gives the keyboard to, ...) reaches the root:
the stack's instance serves editors and the root acts on what they ask.

### Late answers and idle editors

An editor that answers late is shown in a later frame without holding the host
up, its last painting drawn at the size it was painted, never stretched. What lies over its
placer (a dialog, a sheet, a menu), and a bar of a joined dock, of
which its placer draws nothing, changes its place with its
picture: put elsewhere at another size, it keeps the place, clip, turn and size its picture was
drawn for until the app drew the new size, for `LATE_PICTURE` at most, and goes to the new place at
once from then on (be-sdk-root's `held::Places`); presses go by the place shown. Put elsewhere at
the same size, it goes there at once. What lies beneath its placer shows through the hole the placer
painted, so it follows that, its last painting at the view's top left. A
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
surface with under it (`grown-web-host-test`).

Each frame an app draws is two steps of its guest: one lays out and sends
`laid-out`, the next paints.

A call that changes nothing drawn costs no frame, and a frame runs only the
instances something touched, so an idle instance costs nothing. Work off the
frame runs in a worker (projects/be3/guides/adding_an_app.md, Workers; the PDF editor
renders pages in one): its answer wakes the host, which steps the app with it,
and the app asks for a frame through `request_repaint` or a
`be_lib_window_system::app::Waker`.

## Headless

`be BLOCK host` hosts a block from the command line, and `be BLOCK ARGUMENTS` runs the commands of its
app on it (below), with no window, gpu or audio output: `be`
runs be-root in the background (`be_tool_cli::hosting::Hosting`, over be-host-root's `start_root`
and be-wasm-root-host, `Root::in_background`), as Android runs it for a push, and hands it the
block as its task (`Root::with_task`), a `Task` that says what it `Does`. `be` first signs in, which
checks the account, organization and recovery secret, and makes the task of that
(`session::task`). To host, it refuses a type no staged app's manifest `hosts`.

The root asks for its task (`host.task`, afresh for each stack it spawns) and
asks the stack's instance to do it (`CoreCommand::Do`), which signs in as
the account the task names in place of the accounts the device keeps, and keeps nothing of it.
To host, its `Hosts` (be-host-blocks' `hosting.rs`) hosts the block as a block kept hosted: it holds the
block's replica open, so the device is in its session, and whenever no other device hosts it
(`be_host_stack::may_host`) has the root open the type's host component, which claims the lease
(`restart_host`, projects/be3/guides/blocks/hosted.md, "Who hosts"); while another device hosts it
the component is closed and it stands by.

The root says how the task goes (`host.task-said`, a `TaskSaid`), which `be` prints:

- `Stands`, each time it changes: it hosts, or why it waits (`HostingStands`, the words the host
  menu uses too): another device hosts it, it is offline and why, or the account has no access.
- `Told`, what happened meanwhile: the stack's notices, what it keeps and cannot send, and a
  stack that stopped and is started again (as one is under a UI, `stack::respawns`), whose last
  changes may be lost.
- `Failed`, which ends `be` with a failure: the account holds less than Edit on the block or its
  sign-in is refused, the component failed, or the stack did not start or stopped as it started.

Between frames `be` waits on the root's wake and on the time the root asked for its next frame.
The first Ctrl-C, SIGTERM (as a service manager stops it) or SIGHUP (as its terminal closes)
stops it (`be_tool_cli::stopping::asked`, which every command that runs until stopped uses), and a
second exits at once (130, 143 or 129).
Stopping, after a failure too, `be` has the root end its task (`Root::end_task`,
`host.task-ends`): the root has the component's app end and hands the stack what it sent until
then (`headless::shut_down`), then stops the stack, which gives the server up to 5 seconds to take
what is on its way, keeps the rest on the device and answers what it could not keep and whether
some is still unsent (`stop`'s `StackStopped`), and says `Ended`. `be` exits 0 if nothing was lost
and no stack stopped meanwhile
(what is kept is sent the next time it runs there, which it says), else with a failure saying what
may be, as it does when that takes longer than 15 seconds. The stack keeps its data under
`cache/host/<organization>/<account>`, which `be` locks for as long as it runs
(`session::hold_host_data`), so a second `be ... host` of the account and organization on the
machine is refused before it starts. be-tool-cli's `hosting::tests` and
`a_second_be_host_of_an_organization_is_refused`.

### Commands

`be BLOCK ARGUMENTS` (projects/be3/guides/adding_an_app.md, Commands) takes the same path, with these
differences:

- The stack lists one headless editor, of role `Command`, which the root spawns with the module the
  app's manifest names, once: a command that stopped, or whose stack did, is never run again, as what it did
  would be done twice. It counts as no open editor of the block, so nothing is hosted for it.
- The root grants it `Grant::Process`, which only `be` holds: the arguments, the standard streams and
  the exit code of the process (`be_wasm_host::Process`). They cross no protocol, and any other host
  refuses the grant.
- The stack reaches the server with HTTP posts, as `be` does: `be` gives it a network whose sockets to
  the account's server carry their messages so (`be_block_client::Posts`). Where a proxy signs in
  each request the task's token is empty, and the stack signs in with `Credentials::Header`.
- What the stack keeps is in a new directory among the system's temporary files, gone at the end. So
  any number run at once, and an edit that was not sent never is.
- Once the program exits, the root waits until the server took every edit, or took nothing more for 15
  seconds (`sent` in be-root's guest.rs), and `be` exits with the program's code. It exits 1, and says
  that the block must be read before trying again, where an edit was lost or not sent, the program
  stopped without exiting, the server could not be reached for 15 seconds, or `be` was asked to stop.

be-tool-cli's tests of `a_command_…` run a deployed `be` with the counter's.

### Where `be` finds its apps

`be` finds its apps as be-host does (`be_tool_cli::release`), through
`be_host_staged::apps` (as the stack settles them, `be_host_stack::apps`): the manifests, the type modules it reads blocks through
(`be_host_stack::types::app_sources`, projects/be3/guides/type_modules.md, "Hosts"), the apps whose
host components it runs and the commands. No app's wasm, manifest, type module, list or hash is compiled
into it, so an app changing never relinks `be`. A build that was
not deployed reads the apps staged beside it: `//projects/be3/crates/be-tool-cli:dev` stages every
app's manifest, type module and commands, and the modules and data of the apps with a host component
(`HOST_APPS` in its BUCK) and those `-c be3.apps=NAME,...` names, as be-host's `:dev` takes
them (a program's `modules` entry may be `None`, which stages its type module alone);
`:terminal-host`, what a development build uploads as a terminal host (projects/be3/guides/terminal.md),
stages every manifest and type module and no module. The tests stage the counter and the roots, with every app's manifest, through
`BE_BUNDLE`. `:native`, `be` alone as a deploy ships it,
finds none built here. A deployed `be` ships alone, so it reads its release's apps: the
web bundle a deploy publishes at `data/BUILD/web/` on the mirror (projects/be3/guides/hosting.md,
Deploying), staged as be-host stages them, served through
be-host-shipped's `use_assets` (a reader in place of the bundle beside the executable, as
Android's assets are). Serving it downloads nothing (`be` reads its own `build-info.json`,
never the release's), so a command that needs no block type fetches nothing; the first that
names a type reads `apps.json`, and the first that reads a block's content
starts the type modules (`Tracker::types`, every one, since `be sync` asks each type for its
plain form), then, only when it hosts a block or runs a command, the modules of the root, the
stack's instance and the app's host component or commands, and the libraries they link.

What it trusts is what it shipped with, as be-host trusts the apps it ships
with. The deploy writes the release's `apps` into the `build-info.json` beside
every executable it ships, `be`'s too: the bundle's URL and the SHA-256 of its
`hashes.json`, which lists every file of the bundle but `build-info.json` (`hashes` in
projects/be3/buck/program/defs.bzl's `program`). `be` downloads that list and refuses it unless it
hashes to what its `build-info.json` names, then refuses any file that does not
hash to what the list says, so what the mirror serves later cannot change which
manifests, type modules or apps a deployed `be` reads. Each file is kept in `be`'s
cache (`BE3_CACHE`'s `apps/`) under its hash, downloaded through `HTTPS_PROXY` with the
certificates be-block-client trusts (`tls_config`, which takes `SSL_CERT_FILE`'s); a missing file, a mismatch or a release
with no list fails, naming the file. A terminal host's `be` gets the host's own `apps`
(`Metadata::for_be`). A `be` deployed with `--skip-web` names none, so it reads no block
type and runs no host component or command, and says so (`be_tool_cli::apps::found` reports what
could not be read, once, when a command first needs the apps). A development build's
terminal host gets `:terminal-host`'s files uploaded beside it instead (projects/be3/guides/terminal.md).

## Recording a guest

Natively, a guest's step depends on its memory, the frames it was delivered and what its imports
answer, and nothing else, so be-wasm-host hands a guest's `Tape` (be-wasm-host's `tape.rs`), if the
`Recorder` its host was given (`Host::with_recorder`) made it one, all of that: the frames, the export
run, each answer of the gpu's imports, and of WASI's the clocks, `random_get` and the waits. A tape
may answer a call itself, and then the host does not: be-host-recorder's `Reports` (Reports, below)
writes what it hears, and its `Replay` steps the same module through that with no gpu.

- An answer is kept as the canonical ABI has it: a number, or the bytes of a result with each list's
  apart, whose places the guest's `cabi_realloc` gives again in a replay. A new import `bind!` binds
  is on the tape by itself. One written by hand must answer through `answered` or `owed` (gpu.rs), or
  `Call::taped` (wasi.rs) where it is not the same every run.
- Each step keeps a hash of the imports it called, their arguments but for pointers, and the frames it
  sent, and each answer the hash so far: a replay stops at the first call that differs in its import,
  its numbers or the frames sent before it. What a pointer points at is not hashed, so a call that
  differs only there (another buffer written to the gpu) goes unnoticed.
- Two inputs are not recorded: whether a `memory.grow` within the guest's limit fails, as it does where
  the device has no more memory, and how deep the stack goes before it overflows, which is V8's. A
  NaN an instruction makes may also have its sign otherwise on ARM than on x86-64.
- Loading runs the guest's constructors, so it is part of the first step. A step that was interrupted
  has no end in the recording: a replay runs it for two seconds, and says that it hangs (`End::Hangs`).
- Only what the root spawns is recorded. What an app spawns is its worker, which it hands what it
  fetched.
- Not recorded: pure guests, whose runs come out alike by themselves, and the stack, the one instance
  granted files and the network (`sandbox::spawn`), whose answers may be credentials.

A host test records its guests with `Options::reports` (`HostTest::recordings`).
projects/be3/guides/running/replay.md replays a person's.

**The recordings are files**, `reports/logs/{run}-{guest}-{part}`, each zstd frames of whole entries.
A guest writes to a buffer; the recorder's one background thread appends the buffers a second after
4 KB wait and at once from 256 KB, and fewer after 20 s, so the disk rests while nobody does anything,
a host that is killed loses little, and `logs::unpack` reads a file cut short up to its last whole
frame. A frame of 64 KB or more, such as the fonts each guest is given, is a file of its own once a
run (`{run}-large-{hash}`), which the reports name with the parts. A mark ends each guest's part, so a
report names files that no longer change. A file goes once no guest of this run nor report needs it.
Past 256 MB in all whole guests go until 240 are left: those that ended and no report names, the
other ended ones, then those that run, in each the one written last the longest ago first. The list
says of a report that recordings of it are gone (`logs::tidy`).

**What must stay out of a recording** is what reaches beyond the workspace it is of: the account's
sign-in (its password, session credentials, recovery phrase, account and device keys) and other
workspaces' secrets. What belongs to the workspace may be in one: its content, the keys and links in
it, and whatever its apps send on. Only development builds record, in a workspace meant for testing,
which the panel says where recording is turned on.

A guest is recorded from its start until it ends, or until one of these, after which it is recorded
again only once it starts again. The strip says which guests are not recorded and why:

- It is given a frame that says it is secret, or sends one that says a secret may follow: its memory
  may hold the secret from then on. What came before is kept, but for what it was given since it last
  sent anything, as the person may have typed already, and no picture is while it runs.
- It sends a secret with no such word before: the person typed or pasted it as ordinary input. Then
  nothing is kept of it and of the root, through which its input came, nor any picture of this run,
  earlier marks included.
- 32 MB are kept of it since its memory was last copied (below), the large frames it was given since
  among them, as when one step takes that much; 4 MB of all guests, or 32 MB of large frames, are not
  on the disk yet; it was given 4 MB and sent nothing; the disk refuses it; or its files went to make
  room.

**A long recording goes on from a copy of its guest's memory**, which is all of a guest that changes
once it is linked (a host test holds every staged module to that). The limits are `reports.rs`'s
`LIMITS`: past 8 MB on the disk since the last copy, once the guest rested for 2 s, the recorder has
it woken, and the step it then takes, with nothing to do, ends with the copy, made on the guest's own
thread (`Tape::copied`), so that it falls in no scroll. A guest that never rests is copied past 16 MB
whatever it does, which may be felt; the `recorder:` line says how long the longest copy took. Each
time the recorder looks, as it does once a copy is written, it asks one guest more for one, so that
seldom are two held at once. None is made while what came last may still go for a secret. The copy
begins a new file, with the header before it, and the files before the last copy but one go. A report
holds each guest from the last copy made a minute before its mark, or from the one before if the last
is newer, as that may be of when the person already reached for the strip; one of a run that ended by
itself holds all there is. A replay links the same modules, writes the memory over theirs and goes
on, and holds the guest's memory to each further copy it comes to.

**What each frame of a window was put together from** is in the root's recording, between the steps
the root took before and after it (`Keeper::framed`, be-host-recorder's `frames.rs`), so it is kept,
left out, copied and reported as that is. For each frame be-host presents that is when it was made
and due, and for each layer, bottom first, its surface and which of its guest's presents that showed
(counted from 1, as its recording has its calls of `present`), its size, matrix, clip, corners,
opacity, fill and glass, and whether any of it was held on to (`Layer::held`,
`Instance::is_behind`): an older picture, or the place one was drawn for. Only what changed since
the window's frame before is written, so a window at rest writes nothing, and one in which a picture
moves some tens of bytes a frame; that a window closed is written too, and after a copy of the
root's memory come each window's last frames, whole. When a frame was shown follows by itself where
the platform says so, which is only on a display be-host drives (DRM). The strip over the root is in
none, nor what the root's windows show in space, where they are pictures in another root's.

Each recording's header says which guest it is by the ops of the `Instance`s from the root to it
(`tape::Heard::path`), so a replay of the root knows whose recording an instance's is.

**A frame says how secret it is** (`be_wasm_ops::secrecy`, two bits of its first byte), so whoever
keeps frames can tell without decoding them. What it carries says so by its type, as it is encoded,
however deep: be-wasm-password's `Password` that it holds one (`Secrecy::Held`), and its `Masked`,
while it is true, that one may follow (`Secrecy::Ahead`). Every secret on a protocol is therefore a
`Password`, or a `SecretText` where it is kept and shown, never a `String`. A block's content is bytes
to all who carry it, so a kind of content that may hold a secret says so where it is declared
(`BlockContent::HOLDS_SECRETS`), and its content and operations go in frames that are held secret
(`HoldsSecrets`), as do those of a kind the host does not know.

- A view that shows a field a secret is typed in says so in each of its window's asks from the frame
  the field appears in (`window-requests.masked`), before anything is typed there: beui counts them
  (`takes_secret`, which its text area calls where it masks what is typed, and a view whose field
  shows a secret as typed calls itself), an app with another framework sets it itself. The root
  passes it on for its own surfaces and its apps' (`asked-of-window.masked`).
- Frames handed on for others are `be_wasm_ops::Frames` (`Instance::send` and `next`, a `Served`'s),
  which is as secret as the most secret of them. What instances send each other that is no call, a
  worker's jobs and answers, is a frame with no head (`Carried::alone`), which says so too.
- A value that is encoded within another (`be_wasm_ops::encode`) holds none: a build with debug
  assertions stops at one, any other says of all that thread sends from then on that it is secret.
- A host test hears which frames say so with `Options::secrets` (`HostTest::secrets`).

## Reports

A development build's be-host keeps what a person says went wrong, for whoever looks into it. A
deployed one holds none of it: be-host knows only `be_host_root::keeper`'s `Keeper`, and
be-host-recording runs be-host with be-host-recorder's `Reports` as that. `be-host:native`, `:dev`,
`:android` and `:android-dist` are of be-host-recording; `:native-release` and `:android-release`,
which a deploy ships, are be-host alone (`LAYER_USERS` in projects/be3/buck/layers.bzl), and a deploy
refuses an archive that holds the recorder (be-tool-local's `without_recorder`). The web has none.

"Record for bug reports" in the Performance panel turns it on from the next start, and off at once.
Then every guest is recorded (Recording a guest), and:

- **The strip** is the top 20 points of the host's window under its safe area. A tap on it marks a
  moment, and so does Ctrl+Shift+F12 in any of be-host's windows; its end opens the list. The root's
  window is the rest, and it hears nothing of the strip (be-host's `root/reports.rs`).
  The window is first seen once the root has something to show and the strip is drawn, which it
  waits 3 s for at most; the strip alone is nothing to see, and the list is (`frame-done.shows`),
  though the root never drew.
- **be-reports** draws the strip and the list: a root of its own over `be3:root/reports`, on a thread
  of its own (`be_host_root::aside`), so it answers whatever an app or be-root does, and what is
  typed in it is in no recording. It reaches no stack, so it draws in the settings be-root last had
  the host keep (`reporting.kept`). While the list is open it has the host's main window and all its
  input. A report deleted in it can be brought back until the list closes or the host goes behind
  other apps, when it goes; one the host ended before that goes at the next start
  (`reports/deleted.json`). While the session is locked the list does not open, and a moment can still
  be marked.
- **What a report holds** the list says in short. In full: a picture of the window; what the person
  writes; how fast the app ran; the device and the build; why anything stopped; and, from each
  guest's start or a copy of its memory, all it was given: whatever the workspace
  holds, its keys and links, contacts' names and emails, what was copied or pasted, and what a
  terminal showed, with any password typed there or in ordinary text.
- **A mark** keeps the time of the press, the performance report, the device, the build, each
  guest's recording so far with its module's SHA-256 and its step, and what the window showed
  (`Program::wants_capture`). Beside `picture.png` it keeps each app's surface in it as a picture of
  its own, `app-{guest}-{instance}-{surface}.png`: all that was painted on the texture as the gpu
  held it at that moment, also what the window covered or cut off. The gpu copies it then, and the
  keeper's thread waits for that and reads it (`Surfaces::apps`, `AppShot`). `report.json` lists them (`apps`, `InPicture`). There is no picture at all while a
  guest that runs may hold a secret, and those made in this run go once one is given a secret.
  A guest that stops by itself marks one too, once a module a run, of
  which the last ten nobody wrote in are kept.
- **A run that ended by itself in front of the person** is a report at the next start: `Keeper::in_front`
  keeps `reports/logs/{run}.json` until the host closes or goes to the background, where a phone's
  system ends what it likes.
- **A root that stopped** leaves be-host running: the list then fills the window until the person
  closes it.
- **Saving** makes one `reports.zip`, which goes through the save dialog, or in `reports/` where
  that fails, where it is made again, as nobody holds it for that, and stays until a report is
  deleted or the next is asked for. All recordings are one zstd frame of it, `recordings.zst`, as
  the guests share most of what they hold. It has at most 100 MB, as a phone's host holds it whole
  in Java's memory to save it. The root's recordings are tried first, then for each report, the
  newest first, that of the app in front at its mark (the last the person pressed, scrolled or typed
  in, however the pointer went over others since, or that was given another screen to show,
  `Recorded::front`), then the rest; one that does not fit is left out and those after it are still
  tried. `without-recordings.txt` names those left out, and the list says of how many reports some
  are. If the rest is too large, it holds the pictures of the oldest as the list shows them, without
  those of their apps (`small-pictures.txt`).

The performance report's `recorder:` line says what recording costs, the windows' frames among it.
Reports are directories of `reports/` in the host's data directory, and stay until deleted; the file
`reports/recording` is the switch.

## When an app stops

An app that panics stops alone. be-wasm-guest-abi's panic hook hands the
message to the host through `be3:guest/host`'s `panic` (a guest's stderr is only
written on to the host's own, in the web the console, for whoever reads it), and the root logs that it stopped and why. A wasm trap, a failed session, a step not
finished within `STEP_TIMEOUT`, and an accessibility tree that is not one
(projects/be3/guides/apps/editor.md, Accessibility) stop that app the same way. A trap
does not say that the guest's memory ran out; the line Rust's standard library writes
before it does, which the host listens for (`OutOfMemory` in be-wasm-host's wasi.rs,
`outOfMemory` in be-wasm-guest-host's guest.js).

The session's own app shows its notice with a Reload button in its place (`SessionNotice`). What
its children showed is opened again at once. What the app was opening as it stopped, or
everything it showed if it was opening nothing, opens in an instance of its own, so if it stops
again it is known to be at fault, and the app's other editors, in other instances, run on. An
app that stops on the same thing three times within ten minutes is not started for it again
(`children/stops.rs` in be-sdk-root): its placer shows why (`child-status.error`), with a button
that asks the root to try again (`FailedChild`, `shell-message.reopen-child`); a preview shows
its block's label, and a dialog closes. `ChildBlock` shows `FailedChild` over its child itself,
unless its placer gives it `content`, which then says so.

An editor sends each edit to its block in the step that makes it, so what is lost is the step
that stopped, edits still waiting for room to be sent (be-sdk's link.rs), and what the app keeps
for itself: its scroll, or what was typed in a dialog, which opens anew.

Kill in Running Apps is the person's decision, not a stop (`Embedded::end`): everything the app
showed stays closed at once, its places saying it was ended, with the same button.

A toast says only what no place does (`tell_stopped` in be-root): that an app's last changes may
be lost, as it had yet to finish closing an editor, that a preview or a dialog is opened no more
(`be_sdk_root::take_unsaid`), that the session's own app stopped, whose notice the session
picker covers, and that the block stack did. What is opened again by itself is only logged.

### When no session opens

A loader means that something is happening which ends in what it stands for, or in an error. For the
session, whoever knows says so up to the root (be-root's `guest/trouble.rs`), which shows the bar
only while `RootView::under_way` names the work, and else one page that says what failed
(`FailureCard`), with its reason to copy, and what a person can do:

- The stack's `core-view.opening` is the work under way (starting, connecting, reading the settings)
  or why nothing opens: data that does not read, which the person may start over from, asked first
  (`core-command.start-over`, which names what was agreed to and removes it only while it still does
  not read), a file a newer build made, which only an update of the app reads, so nothing else is
  offered (`NotOpened::Newer`), a server out of reach or of another build, settings that do not
  read, or a listing or a session a connected server refused. What is tried again by itself says
  when (`tries`). Offline, it fails only for what the device lacks.
- How the root stands to the stack's instance is `Reaching`: one that does not start, or stops as it
  starts, is started again only as the person asks (`fail_stack`).
- Silence is nobody's to say, so the root judges it (`arrival::Silence`): an instance that loaded and
  answers nothing for ten seconds does not respond. That holds for the stack while the session waits
  on it, and for the session's app until its main view first draws.

What a device keeps is never left out without a word: a value that does not read and is found again
by itself goes, with a line in the log (`Table::found_again`; for an account with a server also what
that lists of its blocks, all of it together, `Table::listed_again`), and any other fails the opening of its
store (`State::load`, `HostStateError::is_unreadable`). Only `host.sqlite3`, the device's
preferences, is cleared with a notice, and a newer build's is left as it is: the host then runs
without keeping any, and its notice asks for an update.

`be_wasm_panic::contain` is what catches the host's panics, and the one way any thread
catches one: every guest thread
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
its threads' workers are terminated. The Apps debug window's Crash and
Kill buttons try both ways an app stops.

An app that stopped starts again as a new instance, which the root spawns (under the root, the
session picker starts a stopped session's app again); no app restarts in place. The host keeps
what a run said and was told in a `Run` (be-sdk-app-host) per app, which goes with it.
