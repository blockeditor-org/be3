# A root's embedded editors are served by the block stack's instance

The block stack's instance serves the content of the editors of the apps a root guest embeds. The
root runs each app: its hello, pacing, screens, input and presents. The stack's instance serves
what the app asks under those editors: block calls, host services, the network, debug and the
published interfaces. The root asks the instance for a block's editor (`be3:stack`'s
`editor-of`), spawns that app, grants it an editor the instance serves (`be3:sandbox`'s
`Grant::Sibling`), and has the instance serve that editor over the grant (`open-editor`).

Everything after that crosses between the app and the instance, over a pipe the host opened for
the grant, and the root sees none of it. The app starts every op, and the instance only answers:
what it has for an editor is a value or a stream the app reads
(projects/be3/crates/be-sdk-api/PROTOCOL.md, An editor's content, is the whole of what an app
does).

The instance's end is be-host-blocks' `ServedApp`: a `Serving` per app instance, with its
manifest's rules, and an `EditorWire` per editor, since each has a grant, and so a connection, of
its own.

## Closing

The root lets go of the editor's place at once, asks the app to close the editor, and takes the
grant back once the app answered. Whatever the app sent before that still arrives, so the last
edit is kept, and taking the grant back is all the instance is told: it then drops what it held
for the editor. An app that never answers keeps its grant until it is stopped; there is no timer.

## Why

- `be3:stack` stays independent of any GUI framework and of the app protocol's types.
- The stack already serves editors with every per-app rule: grants, network hosts, block agents,
  sharing, local ids in checkouts, and access. Serving the app directly reuses that rather than
  copying it into the root.
- A block call takes no hop through the root's one thread, and a call added to the app protocol
  needs no change to the root.
- The instance says what an editor opens as (`shell.opening`), so the opening is the stack's own:
  the role, the translated block ids, whether it may be edited. The root knows only that the
  editor exists.
- An instance that only answers cannot start work in an app, so an app holds nothing of the
  stack's that it did not ask for, and two of them never name the same op.

## Rejected

- **The host serving them** (`be3:root`'s `editor-of`, `open-editor` and the rest): it was how
  editors were served until the root reached the stack's instance on every platform. A root needs
  only the stack to show blocks, and a host needs no block stack of its own.
- **Relaying the editors' frames through the root** (`stack.forward`, `stack.forwarded`): how it
  was until an instance could serve another. The root routed every frame by its op, in ids set
  apart for the stack's, and told the stack of each editor that closed.
- **Editors without content** (the root embeds apps but refuses their block calls): nothing the
  root shows would be usable.
- **One grant per app** rather than per editor: closing one editor would then need a call of its
  own, and what was open under it would not end with it.
- **Waiting for a block to appear** when an editor places one it just made: a block that never
  comes would wait for ever, or need a timer. The placement names the call that made it
  (`child-placements.after`) instead, and an unknown block after that is an error.
