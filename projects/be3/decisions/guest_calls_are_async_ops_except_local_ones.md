# Every guest call is an async op, except calls into the gpu

In the interfaces a guest shares with its host or a client with a server (`#[interface]` modules,
be-wasm-interface), every function is an `async fn`, a `Stream<T>` or a resource's lifetime,
carried as an op of the be-wasm-ops kernel with its arguments and answer in be-wasm-schema's
format, and the macro refuses a function that is none of them. Only the gpu, whose host runs on the
guest's own thread or worker on every platform, has functions that return their result straight into
the guest, in the canonical ABI (projects/be3/decisions/be3_gpu_is_wasi_webgpu.md).

## Why

So native, the web and in process behave the same: only a host on the caller's own thread can answer synchronously, and on the web the host's state is not reachable from the guest's worker. The gpu's flattened wasm arguments keep a per-draw call to a few wasm values with no encoding or copy.

## Rejected

- A component runtime: everything rides the pure-guest ABI instead.
