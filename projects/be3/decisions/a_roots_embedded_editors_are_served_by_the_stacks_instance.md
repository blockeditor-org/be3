# A root's embedded editors are served by the block stack's instance

The block stack's instance opens and serves the editors of the apps a root guest embeds. The root
runs each app: its hello, pacing, screens, input and presents. The stack's instance serves what
the app asks under those editors: block calls, host services, the network, debug and the
published interfaces. The root asks the instance for a block's editor (`be3:stack`'s
`editor-of`), spawns that app, and has the instance open the editor in it (`open-editor`).

Everything after that crosses `be3:stack` as be-wasm-ops frames, each as it was encoded:
- `forward` carries what the app sent on the editor's ops and on the ops it started under them;
- `forwarded` carries what the instance answers, which the root sends the app unread.

The instance's end is be-host-blocks' `Forwarded`: a relayed `Wire` and a `Serving`, with the
app's manifest's rules, as a `Runtime` serves an app of its own. Its connection starts ops with
be-wasm-ops' `RELAYED_BIT`, so they never meet the root's own ops on the same app. The root
therefore routes by op id alone (be-sdk-app-host's `Wire::take_forwarded` and
`Wire::relay_forwarded`). The host takes no part: `be3:root` carries none of it
(projects/be3/plans/host_as_platform_adapter.md, step 8, removed the host's end it had until the root reached
the instance).

## Why

- `be3:stack` stays independent of any GUI framework and of the app protocol's types. It carries
  the protocol's own frames and ids, which any root, beui or not, passes on without reading
  them.
- The stack already serves editors with every per-app rule: grants, network hosts, block agents,
  sharing, local ids in checkouts, and access. Forwarding reuses that rather than copying it into
  the root.
- The routing is structural. Whatever the app starts under an editor the instance opened is the
  instance's, whatever the interface, so a call added to the app protocol needs no change to the
  root.
- The instance opens the editor, so the opening is the stack's own: the instance id, the role,
  the translated block ids, `editable`. What holds of the editor (`editor-context`: whether it may
  be edited, whether this device hosts its block, the focus) reaches it on the same relayed ops.

## Rejected

- **The host serving them** (`be3:root`'s `editor-of`, `open-editor`, `forward` and `forwarded`,
  the host's own `Forwarded`): it was how editors were served until the root reached the stack's
  instance on every platform, and step 8 removed it, so a root needs only the stack to show
  blocks and a host needs no block stack of its own.
- **Editors without content** (the root embeds apps but refuses their block calls): nothing the
  root shows would be usable.
- **Forwarding decoded calls (`Heard`) or a call per interface**: either puts the app
  protocol's types, or a list of its interfaces, into `be3:stack`, which every change to the app
  protocol would have to follow.
