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
- **A host-served grant is delegated, not relayed.** The root asks for the platform's
  `extension(name)` grant as it spawns an app whose manifest names that extension. The host
  checks the manifest itself, and its interface answers the app's calls and watches directly.
  The root and the block stack's instance are not in the data path.
- **A guest-served grant** is an interface the spawner answers itself on its child's channel.
  The root serves the block stack's instance the platform's services this way (`be3:stack`'s
  `services`: the file dialogs, a link opened, a copy), which the instance asks for its editors,
  directly or behind another call of theirs. Claiming an app's own direct calls from the frames
  the root forwards was set aside: the instance needs the platform behind its own calls too (an
  export saved, an import picked, a copy only it can have rendered), so that claim would leave a
  second path beside this one. It does not return with the editor as a grant (below).
- **Identity is the channel.** A grant is installed on one child's channel, so its server knows
  the caller, and the editor by the call's parent op, without the child vouching for anything.
  Whatever the stack says of an editor (that it is the shell) is still its word, checked against
  the app (`can_be_shell`).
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
- The mechanism exists already for net, timers, sound (`audio`) and the type modules' sandbox. A
  grant of another kind is another `Interface`, not another protocol.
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

## The editor as a grant

Not built yet: host steps 27 to 29 (projects/be3/plans/host_as_platform_adapter.md). Items marked
**Choice** are trade-offs awaiting the user's call, each with the option recommended first.

An editor is a grant. When the block stack's instance opens an editor in an app, the root grants
the app an `editor`: one resource per editor, the handle every per-editor call is made under
(projects/be3/plans/a_smaller_app_protocol.md, step 1). What the app does as that editor is under
it, served by whoever has it:

- **Its content** (block calls, host services, the published interfaces the stack serves), served
  by the block stack's instance, which opened the editor and holds every per-app rule
  (projects/be3/decisions/a_roots_embedded_editors_are_served_by_the_stacks_instance.md).
- **Its surface** (its screens, its frames and presents, the input that falls in it), served by
  the root, which embeds every editor. A headless editor (an artifact's exporter, a hosted
  block's component) is an editor granted no surface.
- **What its kind needs from the platform** (sound, an extension, the shell's part of one),
  granted by the root under the editor, as the root decides grants and the host only serves
  them.

Closing the editor revokes its grant: everything made under it ends with `denied`, which is the
protocol's one way to close an editor. An app that shows a child block's editor asks the root to
place one; the root opens it, grants it, and takes it back as it closes. No app hands another
app's editor anything.

What stays the instance's, granted as it spawns: net, timers, files, its randomness, its workers,
and its hello and lifecycle on its spawner's channel. Textures stay on the GPU, named by handle,
and nothing here names a GUI framework.

- **Choice: the content's path.**
  - *Delegated (recommended):* the root grants the app an interface another of its instances
    (the stack's) serves. The host routes the editor's frames between the two channels, and the
    root is no longer in their path. One rule then holds for every grant ("a grant is
    delegated, not relayed"). The cost is a new form in `be3:sandbox`: a grant served by a
    sibling instance, built natively, under sim and on the web (a message port per link between
    two workers).
  - *Relayed, as built:* the root keeps forwarding what the app sends under the editor
    (`stack.forward`, `stack.forwarded`). Nothing new is built, but every block call's bytes
    take one hop more through the root's one thread.
- **Choice: grants per editor or per instance.**
  - *Per editor (recommended):* sound and extensions are granted under the editor op that needs
    them, and a call made under no such editor is refused. A revision preview then has nothing
    that makes the published calls be-host refuses it, and only the shell's editor holds the
    shell's part. That replaces the union the root keeps (be-sdk-root's `GrantsHeld`) and the
    shell flag (`extension-grant.shell`). Each per-editor grant's server checks a call's parent
    op, as `Serving` already routes by op, and be-sdk makes platform calls under an editor (the
    desktop's power calls under the shell's). It guarantees nothing more while the instance is
    the boundary: an app's code chooses which editor a call is made under.
  - *Per instance, as built (the section above):* simpler and built, but a preview in a granted
    instance can play sound, and every editor in the shell's instance gets the shell's watches
    and calls. If this is chosen, "Not per editor" above stands and step 29 keeps only the
    surface grant.
- **Choice: the surface as a grant.**
  - *A grant (recommended):* preview, headless and shown become which grants an editor holds,
    not modes of the protocol. be-sdk-app-host's `Wire` keys its frame cycle by editor, which
    projects/be3/plans/a_smaller_app_protocol.md step 7 reshapes anyway.
  - *The spawner's protocol, as built:* nothing changes, and headless stays a mode the root and
    the app both know.
- **Claiming an app's direct calls does not come back.** The platform services the stack needs
  stay `be3:stack`'s `services`, which the root serves the instance. An app's own platform calls
  are extension grants the host serves. With the editor's content served by the stack, nothing
  in an editor's frames is left for the root to claim.

## Rejected

- **Relaying through the stack's instance and the root** (the `published-calls`,
  `published-watching` and published values once built, and `service-requests`): every platform
  value and call crosses two extra processes, which each bound, account and forget it, and the
  host takes the stack's word for which app asked.
- **A broker that reads calls' arguments** to decide what to forward: routing reads only a frame's
  head (kind, op, method), as `Serving::ours` does. A broker that decodes arguments copies every
  large frame and puts policy in the transport.
