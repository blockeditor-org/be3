# The block stack instance serves its editors; the root relays their frames to it

Once the block stack is an instance the root guest spawns (projects/be3/plans/host_as_platform_adapter.md,
The block stack), that instance runs the whole of what the host runs of the stack today: the worker, the
reader over its `Seen`, the core (accounts, keys and organizations: `host-view`'s `stack`) and the block serving
of be-host-blocks' `Forwarded` and `Serving`, with every per-app rule. It exports
`be3:stack`, which takes over, with the same shapes, every block-stack call `be3:root`'s `host`
answers today (`core`, `ask-core`, `make-secret`, `saving`, `editor-of`, `open-editor`,
`forward`, `forwarded` and the other editor calls). What only the host knows stays with
`be3:root`'s host: its own view beside the stack's `core-view` (`host-view`) and its own
commands (`ask-host`). The root reaches it over the instance's
channel, and relays an editor's frames to it as it relays them to the host now, routing by op id
alone (be-sdk-app-host's `Wire::take_forwarded` and `relay_forwarded`).

What crosses between the root and the stack is `core-view`, `saving`, the answers to the
root's own calls and the editors' frames. `Seen` never crosses.

## Why

- `BlockStore` and `Instances` answer synchronously from the stack's state. In the stack's
  instance that state is local, so they move unchanged in kind, rather than being rewritten as
  round trips.
- A slow query, an import or a large snapshot runs on the stack's thread or worker. It never
  holds up a root frame, which the plan asks of apps' block calls.
- The smallest update is the one that never crosses. Editors already receive content as a
  snapshot and then the block's own operations, so moving the readers next to the worker
  removes the copy of `Seen` the root would otherwise hold. Without that copy, open blocks'
  `Content`, the outbox and editors' queued frames are never resent whole.
- The root stays small and independent of the block stack's crates. It already links beui and
  the compositor; it would otherwise also link the graph, the replicas' bookkeeping and SQLite's
  types.
- One protocol shape moves rather than changing: be-root and be-sdk-root call `be3:stack`
  where they called `be3:root`'s `host`. The interim, in which be-host serves those calls, can
  serve `be3:stack` itself, so the move lands in steps.

## Rejected

- **The root holds the reader** (a copy of `Seen`, as the web's page does today, with
  `BlockStore` in the root). The root would take every update the page takes now, including
  each open block's `Content` whole on every edit, which is the cost the plan asks to cut. Every
  frame of the root would also read a large shared state, and the root would link the stack's
  crates.
- **`BlockStore` in the root over asynchronous messages to the stack.** Every editor call
  becomes a round trip that is decoded twice, and the trait's synchronous answers would have to
  become futures throughout be-sdk-app-host for no gain over relaying the frames.
- **The core in the root** (the plan once called the `core`/`ask-core` pair interim, to go once the core
  is "the root's own"). The core is accounts, keys and organizations, all held by the stack's
  `Peer`. Putting it in the root would split one state across two instances. The pair stays,
  moved to `be3:stack`.
