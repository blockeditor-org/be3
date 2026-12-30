# A grant is an interface a spawner hands its child

What an instance may do beside its frames is a grant: an interface its spawner hands it as it
spawns it (`be3:sandbox`'s `config.grants`), answered at the child's own end of its channel by
whoever serves it. That is either the spawner itself, or whoever the spawner holds the grant from,
and ultimately the host. The child cannot tell which. be-wasm-capabilities-host's `Serving`
already routes a child's frames this way: a call whose method a granted part accepts
(`Interface::accepts`) is answered at the child's end, on its thread, never through the spawner,
and every other frame goes to the spawner, which steps it.

- **A spawner grants only what it holds**, and the host checks it. What a guest holds is
  be-wasm-sandbox-host's `Holds`: the root's, what its host gives it, and any other's, what its
  spawner granted it. A grant the spawner does not hold refuses the spawn, and the child says why
  from `next`. A grant may be narrowed on the way down, and the host checks it as a subset of what
  the spawner holds: a directory within its own, an extension without its shell part, some of its
  modules. The extension's record leaves room for narrower forms, such as some of its interfaces, or
  watches only.
- **The root is no exception.** Any guest may spawn others with the permissions it holds or fewer,
  through the one sandbox every guest gets. The root's differs only in holding everything the host
  offers, never in a rule or a call of its own: one set of checks
  (be-wasm-capabilities-testing's `checks`) runs in a root, an app and an app's child, natively and
  on the page.
- **Instances and memory are held too.** A sandbox is granted with how many instances it may have
  and the memory they may hold together, which come out of its spawner's until the instance stops or
  the sandbox is taken back. So what the root holds bounds everything below it.
- **Drawing is a grant** (`display`), which the root gives the apps and not their workers.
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
  second path beside this one. It does not return with the editor as a grant (below).
- **Identity is the channel.** A grant is installed on one child's channel, so its server knows
  the caller, and the editor by the call's parent op, without the child vouching for anything.
  Which instance is the shell is the root's to say: it grants the shell only to the instance the
  session's block opens in one of the session's editors in (be-sdk-root's `session_kind`).
- **Revocation:**
  - The spawner revokes a grant from a running instance (`instance.revoke`): what it holds open
    (watches, pending calls, sockets, streams) ends with `denied`, and later calls are refused.
  - A host-served interface drops or changes its state the same way. The session's shell is
    such a change: `ExtensionGrant::shell`, granted again to the instance as the root's shell
    editor opens or closes, sets the instance's flag.
  - A grant taken from an instance is taken from every instance below it, which held it only
    through that one.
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
  - the watches the block stack publishes itself (an account's storage, say), which whoever serves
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
- The root grants every app it embeds the sandbox, with the app's workers, for as long as it runs:
  what an app spawns can do no more than it can, so it gains computing, not reach.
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
  since the app chooses which editor a call comes from. Revisit this if we keep making bugs where
  a permission is used in the wrong context and tests miss them because the app was open in both
  contexts: a preview playing sound, say, which works only while a tab of the same app is open.

## The editor as a grant

An editor is a grant. When the block stack's instance opens an editor in an app, the root makes
the app an `editor`: one resource per editor, which names the grant its content is served by. It
has two parts, each served by whoever has what it gives:

- **Its content** (block calls, host services, the published interfaces the stack serves), served
  by the block stack's instance, which opened the editor and holds every per-app rule
  (projects/be3/decisions/a_roots_embedded_editors_are_served_by_the_stacks_instance.md). It is
  delegated: the host routes its frames between the app's channel and the instance's, and the root
  relays none.
- **Its surface** (its screens, the input that falls in them, how it is shown), served by the root,
  which composites, on the app's own connection. A headless editor (an artifact's exporter, a
  hosted block's component) is an editor the root gives no screens, not a mode the protocol names:
  the root knows which editors it shows, and refuses `denied` what one it shows nowhere tells its
  shell. What happens to the editor there (a drag over it, a dismissal) is in the app's one stream
  of input, in order with what the person does, and names the editor as a screen does. A stream for
  each editor has room of its own, so what it tells would pass the input that waits at the root for
  a busy app.
- **An app has one frame loop, not one per editor.** Its screens each name their editor. An app
  draws all its editors in one pass and presents them at once, so two editors of it (a deck and its
  slide's preview) show one edit in the same frame. A surface for each editor would take a draw
  and a present for each, in passes that show different moments, to tell apart what the screens
  tell apart already.
- **Nothing orders its content against its surface**, since they come from two servers. What needs
  both comes in one message: the answer that accepts an artifact's settings carries them.

Closing the editor revokes its grant: everything made under it ends with `denied`, which is the
protocol's one way to close an editor. An app that shows a child block's editor asks the root to
place one; the root opens it, grants it, and takes it back as it closes. No app hands another
app's editor anything.

Both interfaces follow from the one sandbox every guest gets, with no rule that names
the root or the stack:

- **An interface a sibling serves.** Any spawner may hand one instance it spawned an interface
  another instance it spawned serves. The spawner holds what its children
  serve it, so it still grants only what it holds, and revoking works as for any delegated grant.
  The root does this with the stack's instance; an app may with two of its own.
  - It is `be3:sandbox`'s `Grant::Sibling`, given and taken back while both run. The spawner names
    it, and each end opens it by that name: the one it is granted to as a `Held`, and the one that
    serves it as a `Served`, whose `next` and `send` carry the frames as an instance's do.
  - A frame is routed by its op's lineage, not its method: whatever is called under the `Held` goes
    to the one that serves it, so the host needs no list of what the two speak. What the host itself
    answers the instance (net, timers, an extension) it answers there too.
  - The one that serves it only answers. It has nothing to ask of an instance it did not spawn, but
    through what that asks of it.
  - It ends `denied` at the holder, and `next` says so at the one that serves it, as it is taken
    back or either of them stops. What the holder had sent by the last its spawner heard of it
    still arrives first: the spawner tells the one that serves it how many messages that is, as
    nothing on the web orders what crosses between the two against what their spawner says.
  - What crosses and waits for either end is not bounded, as all plugins are trusted for now.
- **A surface is held, narrowed and handed on.** Decided but not built, with handing on any other
  interface the spawner holds itself: projects/be3/plans/deferred/surfaces_handed_on.md. An app that spawns an instance which draws grants
  it a surface within its own: a region of the app's view, which the app places as it places a
  child block's editor. The root serves the narrower surface directly, as any delegated grant is
  served, so it paces the child, routes it the input that falls in the region, and names its
  textures in the layer list; no frame of it crosses the app. Taking the app's surface back takes
  the child's. The host composites handles the root names, whoever spawned the instance that
  drew them. `be3:root` takes no part, as it is only how the host and its root run a frame.

What an editor needs from the platform (sound, an extension, the shell's part of one) is not under
its handle. Those stay the instance's, as the union above. So do what the instance holds from its
spawn (net, timers, files, its randomness, the sandbox) and its hello and lifecycle on its
spawner's channel. Textures stay on the GPU, named by handle, and nothing here names a GUI
framework.

Claiming an app's direct calls does not come back. The platform services the stack needs stay
`be3:stack`'s `services`, which the root serves the instance, and an app's own platform calls are
extension grants the host serves. With the editor's content served by the stack, nothing in an
editor's frames is left for the root to claim.

## Rejected

- **Relaying through the stack's instance and the root** (the `published-calls`,
  `published-watching` and published values once built, and `service-requests`): every platform
  value and call crosses two extra processes, which each bound, account and forget it, and the
  host takes the stack's word for which app asked.
- **A broker that reads calls' arguments** to decide what to forward: routing reads only a frame's
  head (kind, op, method), as `Serving::ours` does. A broker that decodes arguments copies every
  large frame and puts policy in the transport.
- **Relaying an editor's content through the root** (`stack.forward`, `stack.forwarded`, as once
  built): every block call takes one hop more through the root's one thread, and it is an
  exception to "delegated, not relayed".
- **An editor's surface as part of the spawner's protocol**: headless stays a mode both the root
  and the app know, and an instance an app spawned has no way to draw but through the app.
