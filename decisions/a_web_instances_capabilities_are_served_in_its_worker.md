# A web instance's capabilities are served in its worker

On the web, a sandbox instance granted `be3:capabilities` (plans/host_as_platform_adapter.md,
step 5b) has its calls answered in its own worker, as natively they are on its own thread: a
small capabilities host, be-wasm-capabilities-shim, a wasm-bindgen module as the gpu shim is,
which be-wasm-guest-host's `guest.js` loads beside a granted instance. Its frame routing is
native `Capable`'s, shared rather than copied. It splits what the guest sends into the calls it answers and the frames for
the page, and steps the guest itself when an answer arrives. Its JS surface is only
`setTimeout`/`clearTimeout`, `WebSocket` and `fetch`. The `program` rule binds it beside every
bundle that binds anything with wasm-bindgen, so no bundle lists it separately.

Files are WASI, not `be3:capabilities` frames, and are served beside the instance rather than in
its worker: a files.js worker of its own (be-host's `web/files.js`, the one that serves be-host's
own files) answers its file calls from the granted directory of the origin private file system,
as `/data`. Opening a sync access handle, and every step to it, is asynchronous, which a guest
blocked in a WASI call cannot wait on in its own worker, so its wasi.js waits on the files worker
with `Atomics.wait`, as be-host's worker does. A guest's memory is never shared
(decisions/guests_are_single_threaded.md), so files.js cannot reach it as it reaches be-host's:
the guest's wasi.js marshals each call through a window of shared memory, copying in what the call
reads and out what it writes, by one table of what each call's arguments are (`FILE_ARGUMENTS`
beside `FILE_CALLS`), and splits a read or write longer than the window into calls of what fits.
be-wasm-guest-host's `WebGuest`, which starts the instance's worker, starts the files worker
beside it and ends it with it.

Two live instances granted the same name each have a files worker, so the second finds a file
the first holds busy (`EBUSY`), where natively both reach the one directory (plans/backlog.md).
Files asynchronous to the guest, as `net` and `timers` are, are plans/deferred/async_guest_files.md.

## Why

- An app's network bytes (a large fetch, a chatty WebSocket) never cross the page's main thread:
  served on the page, each would be decoded there and posted twice, competing with the frames the
  page draws, whose latency is what the root's pacing protects.
- Files must be served off the page anyway: OPFS's synchronous access handles, which SQLite's
  synchronous calls need, exist only in workers, and the files worker answering beside the
  instance is the one be-host's own files use, so there is one file system on the web.
- A socket's message wakes the instance without waiting on its spawner or the page, as 5a's
  "never through the spawner's steps" asks.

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
