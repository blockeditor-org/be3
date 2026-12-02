# A web instance's capabilities are served in its worker

On the web, a sandbox instance granted `be3:capabilities` (plans/host_as_platform_adapter.md,
step 5b) has its calls answered in its own worker, as natively they are on its own thread: a
small capabilities host, be-wasm-capabilities-shim, a wasm-bindgen module as the gpu shim is,
which be-wasm-guest-host's `guest.js` loads beside a granted instance. Its frame routing is native `Capable`'s, shared
rather than copied. It splits what the guest sends into the calls it answers and the frames for
the page, and steps the guest itself when an answer arrives. Its JS surface is only
`setTimeout`/`clearTimeout`, `WebSocket`, `fetch` and, for files, OPFS's sync access handles.
The `program` rule binds it beside every bundle that binds anything with wasm-bindgen, so no
bundle lists it separately.

## Why

- An app's network bytes (a large fetch, a chatty WebSocket) never cross the page's main thread:
  served on the page, each would be decoded there and posted twice, competing with the frames the
  page draws, whose latency is what the root's pacing protects.
- Files must be served in the worker anyway: OPFS's synchronous access handles, which SQLite's
  synchronous calls need, exist only in workers. One place serves every capability, as natively.
- A socket's message wakes the instance without waiting on its spawner or the page, as 5a's
  "never through the spawner's steps" asks.

## Rejected

- **Net and timers served on the page** (`WebGuest` splitting each step's frames before the
  sandbox's `Server` takes them, answering with web-sys): far less to build and no new module
  kind, but every byte an app reads or writes would cross the page's main thread twice.
- **The capability calls answered in JS in `guest.js`**: the calls are be-wasm-ops frames, whose
  decoding and routing would be written a second time, in another language.
