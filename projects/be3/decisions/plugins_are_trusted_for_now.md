# Plugins are trusted for now; the host does not sanitize what a guest sends

Every plugin the host runs, an app, its workers, the root, the block stack and the modules they
spawn, is trusted for now (the user's decision, December 2026). The host does not filter or
sanitize what a guest sends it: a guest's request goes with the method, URL and headers it gave,
a WebSocket handshake with the headers it gave, to any host. The host still adds what it needs
itself (the gateway's credential, which takes the place of any a guest sent), and still refuses
what it cannot carry (a header HTTP cannot hold fails the request), but it guards against no
hostile guest.

What a guest may reach at all is still decided by its grants (`be3:sandbox`'s `grant`s, and
what the host starts the root holding, be-wasm-sandbox-host's `Holds`): a capability not
granted is refused. Grants are the extension point for untrusted plugins later.

## Why

- No plugin is untrusted today, so guarding against one costs code and tests and protects
  nothing: projects/be3/plans/host_as_platform_adapter.md adds no security boundary either.
- Filtering a trusted guest's input breaks it in ways it cannot see: a header it needs is
  dropped, a server on the local network is unreachable.
- One place to add a boundary later: grants already decide what an instance reaches, so an
  untrusted plugin gets fewer grants, or a narrower `Net`, rather than checks spread over the
  transports.

## Rejected

- **Sanitizing guest requests now** (header skip lists, request-line checks, plain URLs only
  to this machine), which the first review of the native capabilities asked for: a defence against a hostile
  guest the product does not run.
