# A web instance's capabilities are served in its worker

On the web, a sandbox instance granted `be3:capabilities` (or the sandbox, below) has its calls answered in its own worker, as natively they are on its own thread: a
small capabilities host, be-wasm-capabilities-shim, a wasm-bindgen module as the gpu shim is,
which be-wasm-guest-host's `guest.js` loads beside a granted instance. Its frame routing is
native `Capable`'s, shared rather than copied. It splits what the guest sends into the calls it answers and the frames for
the page, and steps the guest itself when an answer arrives. Its JS surface is only
`setTimeout`/`clearTimeout`, `WebSocket`, `fetch` and `MessagePort`. The `program` rule binds it beside every
bundle that binds anything with wasm-bindgen, so no bundle lists it separately.

Files are WASI, not `be3:capabilities` frames, and are served beside the instance rather than in
its worker: a files.js worker (be-host's `web/files.js`, the one that serves be-host's own files)
answers its file calls from the granted directory of the origin private file system, as `/data`.
Every live instance granted one directory shares its one worker, each with descriptors of its
own and its calls answered one at a time, so two reach the same files through the same handles,
as natively they reach the one directory; a sync access handle one worker holds would leave a
file busy to another. Opening a sync access handle, and every step to it, is asynchronous, which a guest
blocked in a WASI call cannot wait on in its own worker, so its wasi.js waits on the files worker
with `Atomics.wait`, as be-host's worker does. A guest's memory is never shared
(projects/be3/decisions/guests_are_single_threaded.md), so files.js cannot reach it as it reaches be-host's:
the guest's wasi.js marshals each call through a window of shared memory, copying in what the call
reads and out what it writes, by one table of what each call's arguments are (`FILE_ARGUMENTS`
beside `FILE_CALLS`), and splits a read or write longer than the window into calls of what fits.
be-wasm-guest-host's `WebGuest`, which starts the instance's worker, joins it to its directory's
files worker (`Files`), started for the first instance granted the directory and ended with the
last, which lets go of what an instance held open as it leaves. An instance that spawns others hands
them directories inside its own, so the worker that answers it answers them too, reached through a
port that comes with its sandbox (`Files::nest`).

Sound is answered in the worker too, but plays on the page, as only a window reaches Web Audio:
`WebGuest` hands the worker one end of a channel (`Grants::audio`), and the page's end opens an
`AudioWorkletNode` of one shared `AudioContext` for each stream the shim opens, passing the
stream's own channel on to the node's processor (be-wasm-guest-host's `web::audio`). The worker
then feeds the processor directly, and the page carries no samples. The processor converts the
stream's rate and channels as rodio does natively, and reports what it played and holds, which
answers the worker's writes once less than `audio::LEAD` waits. The context starts at the
person's first press where the browser holds it until then.

A grant given to a running instance, or taken back (`instance.grant`, `instance.revoke`), is a
`regrant` message to its worker, which the shim serves as natively `Serving::regrant` does. The
page posts it once the frames sent before it are on their way, so the worker takes it between
the steps of the frames before and after it. A worker loads the shim even when its instance
starts with no grant, unless it runs a pure guest, so a grant given later has it to join. Sound given later is a new channel
to the page's Web Audio, and taken back, that channel closes with its streams. What one instance
serves another (`Grant::Sibling`) comes with a port to the other's worker, over which the two
shims pass the frames; the page, or the worker that spawned them, sees none. Each worker says with
its step's report how many it sent and took in and which calls it waits on, so `settled` and
`drive` wait for them as natively.

## One spawn API; a guest's children run wherever its own capabilities are served

There is one API for spawning wasm, be-wasm-sandbox-host's `Server` (`be3:sandbox`), and a guest
granted the sandbox is served it as `granted_interface`, wherever that guest's capabilities are
served: natively on its own thread, on the web in its worker, by be-wasm-capabilities-shim's
`Serving`, which links the sandbox's web half (`granted_sandbox`). Its children are then that
worker's own nested workers, started as the page starts its own. The page hands the grant on as
it hands on the others: be-wasm-sandbox-host makes it (what the guest holds, each module at the
URL it is shipped at, made absolute on the page since the worker runs from a blob),
be-wasm-guest-host's `Grants::sandbox` and `guest.js` carry it without reading it, and the shim
gives it back to be-wasm-sandbox-host. Native and web differ only inside be-wasm-sandbox-host;
nothing outside it names what the granted guest spawns.

Rejected: **the page serving a guest's sandbox** (its frames split on the page, the sandbox's
calls answered there and the rest passed to its spawner). It is less to build, but it is a second
path beside the one spawn API, and every frame between the guest and its children (a block
stack's content with its type modules) would cross the page's main thread twice, which is what
serving net on the page was rejected for above.

Files asynchronous to the guest, as `net` and `timers` are, are projects/be3/plans/deferred/async_guest_files.md.

## Why

- An app's network bytes (a large fetch, a chatty WebSocket) never cross the page's main thread:
  served on the page, each would be decoded there and posted twice, competing with the frames the
  page draws, whose latency is what the root's pacing protects.
- Files must be served off the page anyway: OPFS's synchronous access handles, which SQLite's
  synchronous calls need, exist only in workers, and the files worker answering beside the
  instance is the one be-host's own files use, so there is one file system on the web.
- A socket's message wakes the instance without waiting on its spawner or the page, as native
  capabilities' "never through the spawner's steps" asks.

## Rejected

- **Net and timers served on the page** (`WebGuest` splitting each step's frames before the
  sandbox's `Server` takes them, answering with web-sys): far less to build and no new module
  kind, but every byte an app reads or writes would cross the page's main thread twice.
- **The capabilities host built as a pure guest** (a wasm module whose only imports are its
  transport and a pure guest's few WASI calls): every browser API it reaches (`WebSocket`,
  `fetch`, `setTimeout`) would need a JS import written by hand, where wasm-bindgen writes them.
- **The capability calls answered in JS in `guest.js`**: the calls are be-wasm-ops frames, whose
  decoding and routing would be written a second time, in another language.
- **Files answered in the instance's own worker through JSPI** (`WebAssembly.Suspending`, the
  file calls async and the guest suspended on them): no copying and no helper worker, but every
  call into the guest would be made through `WebAssembly.promising`, changing how every instance
  is stepped, not every browser supports it, and it is a second file system beside files.js.
- **Files as a message protocol**: the guest's wasi.js decoding each call into a request (a path,
  the bytes to write) and the helper answering with results: as much per-call code as the window,
  with files.js's handlers rewritten rather than reused.
