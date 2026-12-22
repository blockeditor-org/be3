# A grant is an interface a spawner hands its child

What an instance may do beside its frames is a grant: an interface its spawner hands it as it
spawns it (`be3:sandbox`'s `config.grants`), answered at the child's own end of its channel by
whoever serves it. That is either the spawner itself, or whoever the spawner holds the grant from,
and ultimately the host. The child cannot tell which. be-wasm-capabilities-host's `Serving`
already routes a child's frames this way: a call whose method a granted part accepts
(`Interface::accepts`) is answered at the child's end, on its thread, never through the spawner,
and every other frame goes to the spawner, which steps it.

- **A spawner grants only what it holds**, and the host checks it. The root holds what the host
  lets it grant (be-wasm-sandbox-host's `Capabilities`). Any other spawner holds what its own
  spawner granted it. A grant the spawner does not hold refuses the spawn, and the child says why
  from `next`. A grant may be narrowed on the way down. The grant's record leaves room for a
  narrower form, such as some interfaces of an extension, or watches only, and the host checks it
  as a subset of what the spawner holds.
- **The root is no exception.** Any guest may spawn others with the permissions it holds or fewer,
  through the one sandbox every guest gets. The root's differs only in holding everything the host
  offers, never in a rule or a call of its own. Not built yet: only the root's
  sandbox grants what it spawns anything (projects/be3/plans/host_as_platform_adapter.md, step 40).
- **A host-served grant is delegated, not relayed.** The root asks for the platform's
  `extension(name)` grant as it spawns an app whose manifest names that extension. The root
  decides from the manifest and the host serves what it grants, trusting its root; its interface
  answers the app's calls and watches directly.
  The root and the block stack's instance are not in the data path.
- **A guest-served grant** is an interface the spawner answers itself on its child's channel.
  The root serves the block stack's instance the platform's services this way (`be3:stack`'s
  `services`: the file dialogs, a link opened, a copy), which the instance asks for its editors,
  directly or behind another call of theirs. Claiming an app's own direct calls from the frames
  the root forwards was set aside: the instance needs the platform behind its own calls too (an
  export saved, an import picked, a copy only it can have rendered), so that claim would leave a
  second path beside this one. It returns with the editor as a grant, below.
- **Identity is the channel.** A grant is installed on one child's channel, so its server knows
  the caller, and the editor by the call's parent op, without the child vouching for anything.
  Which instance is the shell is the root's to say: it grants the shell only to the instance the
  session's block opens in one of the session's editors in (be-sdk-root's `session_kind`).
- **Revocation:**
  - The spawner revokes a grant from a running instance (`instance.revoke`): what it holds open
    (watches, pending calls, sockets, streams) ends with `denied`, and later calls are refused.
  - A host-served interface drops or changes its state the same way. The session's shell is
    such a change: `extension-grant.shell`, granted again to the instance as the root's shell
    editor opens or closes, sets the instance's flag.
  - A delegated grant holds a token derived from its spawner's, so revoking the spawner's
    revokes it.
  - An instance stops with the spawner that holds it (a root restarting), and its grants go
    with it.
  - A guest-served grant is revoked by its server, which stops answering and ends its ops.
- **What stays outside grants:**
  - the app protocol's own frames and lifecycle, rendering and presents (textures stay on the
    GPU, named by handle), and input;
  - files, which are WASI preopens;
  - the randomness seed;
  - a worker's own messages;
  - a type module's protocol, which is wholly its spawner's (the stack's) and names no call
    anyone else answers;
  - the watches the block stack publishes itself (`watches::STACK_OWNED`), which whoever serves
    the editor answers.

## Why

- One path for every editor, whoever spawned it and whichever instance its block stack runs in.
  A platform value reaches an app from the host that has it, not through the root and the
  stack's instance (as a relay once built did), and a service a guest can give is given by that
  guest, not queued for it by the instance (as `service-requests` once was).
- The host trusts its own check of the app's manifest, not a guest's word, for what the platform
  exposes. Identity costs nothing when it is the channel.
- The mechanism exists already for net, timers, sound (`audio`) and the sandbox. A
  grant of another kind is another `Interface`, not another protocol.
- The root grants every app it embeds the sandbox, for as long as it runs: what an app spawns,
  its workers and modules it compiled, can do no more than it can, so it gains computing, not reach.
- The root grants sound to every app it embeds as an editor or the shell: any app could play through the relay it replaced
  (`be3:root`'s `host.play-audio`), and a stream plays nothing until the app writes to it. A host
  with no output grants streams that say so as they open.

## An instance holds the union of its editors' grants, changed while it runs

A permission the person approves while an app runs, such as the camera, has to reach the app
then, and go again when the person withdraws it, with nothing restarted. Gating an interface
granted at spawn until the person approves would be a second path beside grants. So the sandbox
API grants and revokes an interface on a running instance (`instance.grant`, `instance.revoke`),
and revoking ends what the grant holds open (its watches, its pending calls) with an error.
Grants at spawn stay, for what an instance needs from its start; timers and files are granted
only then and are refused later, as a WASI preopen cannot be taken back. A grant changes after
the frames the spawner sent before it are stepped, so the instance's calls made before it are
answered as before it.

- **The union of its open editors' needs.** Each way an editor is opened (as the session's
  editor, in a tab, as a preview, as the shell, headless) needs its own set of grants. An
  instance holds the union of the sets of the editors it has open, limited to what the root
  holds and the person approved for the app. The root keeps it current (be-sdk-root's
  `GrantsHeld`): opening an editor adds what its set brings, and closing one revokes what no
  editor still open needs. An app open only as a preview holds only a preview's grants: no sound
  and no extension. The shell holds its extensions with `shell`, which goes once no shell editor
  is open.
- **The person approves an app, not an editor.** A permission prompt names the app, and an
  approval applies to every instance of it while it stands.
- **The instance is the security boundary.** Its editors share its code and memory, so while an
  app is open both as an editor and as a preview, the preview can use the editor's grants
  through the app's own code. That is accepted while apps are trusted. Where it is not, the root
  opens previews in an instance of their own (one per app, shared by its previews) and the
  grant mechanism stays as it is; separate instances cost a second copy of the app and of the
  content a preview shows.
- **Not per editor.** Checking each call's editor against grants of its own would add
  bookkeeping to the sandbox, the host and every grant's server without guaranteeing anything,
  since the app chooses which editor a call comes from.

## Under study: the editor as a grant

Not built. The app protocol itself could be granted: an editor's frames, its rendering and its
input, handed to an app by the root, which embeds every editor. It is a question of what kind of
editor something is, not of permissions, which the union above settles.

- A headless editor (an artifact's exporter, a hosted block's component) would be an editor
  without the surface grant.
- The root is what embeds every editor. An app that shows a child block's editor asks the root
  to place one there, and the root opens it, hands it its surface (its region, its frames and
  the input that falls in it) and any other grants, and takes them back when it closes. No
  app hands another app's editor anything directly.
- What it would change: who serves the editor-facing calls (the embedder, by delegation) and when
  they are granted. What it would not change: textures stay on the GPU and are named by handle,
  and the protocol stays independent of any GUI framework.

## Rejected

- **Relaying through the stack's instance and the root** (the `published-calls`,
  `published-watching` and published values once built, and `service-requests`): every platform
  value and call crosses two extra processes, which each bound, account and forget it, and the
  host takes the stack's word for which app asked.
- **A broker that reads calls' arguments** to decide what to forward: routing reads only a frame's
  head (kind, op, method), as `Serving::ours` does. A broker that decodes arguments copies every
  large frame and puts policy in the transport.
