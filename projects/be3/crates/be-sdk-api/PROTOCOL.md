# The app protocol

The host and an app speak the `be3:app` protocol, its world `editor-app`, defined in Rust in
this crate (`#[interface]` modules, projects/be3/plans/unified_serialization.md, Design) and carried by
be-wasm-ops in be-wasm-schema's format; `editor_app` gathers the world's calls (`Call`) and serves
its exports (`executor`). Its names below are the protocol's own, in kebab case, as the
description of the protocols for other languages gives them; in Rust they are snake or camel
case (`editor-event` is `EditorEvent`, `host-services` is `host_services`). The world imports:

- wasi:webgpu and `be3:gpu` (projects/be3/crates/be-wasm-gpu-abi/wit, WIT in the canonical ABI), the gpu the app
  draws with and the surfaces it draws into, answered inside the app's own
  worker or thread;
- `host` (`host`): the handshake (`connect`, the app's first call), what a
  frame tells the host besides itself (`layout`, `frame-needed`,
  `missing-characters`) and the watches of its surroundings (the person's
  preferences and the UTC offset), fonts and input;
- `blocks` (`blocks`): the blocks an editor reads and changes, its replicas,
  the graph, history, heads, artifact states, version control and who may
  view the editor's block, named;
- `shell` (`shell`, with its shapes in `shell_types`): what an editor tells
  the shell around it: its children, audio and creations, and what it asks the
  shell to do. Everything one way is a `shell-message` in a `tell`, sent once a
  pass in the order the editor made the messages; what the editor tells inside
  the pass's block calls follows in a second `tell`. What is so of the editor
  now is no message but its `editor-state` or a view's `view-state`, in the
  layout commit;
- `host-services` (`host_services`): what an editor asks of the host and
  waits for, files, revisions, access and staged data;
- `network` (`network`): the app's only network, its fetches and the links
  it opens;
- `account` and `contacts` (`account`, `contacts`): the account's standing in the
  organization open (its role and the base of block links), what the host says
  of the device (the preferences it has, its effects, whether it shows pushes),
  and the account's contacts, which the host answers only to the shell;
- the interfaces of `be3:desktop` (`desktop`), an extension
  beside the core protocol rather than part of it: what a host running a desktop
  (a Linux session, or Windows) offers the editors that draw it, one interface
  per part of the desktop (windows, input devices and remaps, displays, power, media, Wi-Fi,
  e-paper, notifications, the screen lock, programs, the tray). Its `windows`
  watch lists only what a shell needs to place each program window and match it
  to a tab (id, kind, parent, modal, program id, origin); the shell places a
  window as a `window` child and hears and asks everything else through that
  child, as for any child. An app's
  manifest names the extensions it uses (`extensions`); the host answers a call
  into one it did not name `denied`, and a host without a desktop answers its
  watches `unsupported`;
- `be3:debug/debug` (`debug`), the debugging extension, beside the core
  protocol too: performance measurements, simulating a lower access to a block,
  and which catalog templates are for debugging (the picker's Debug group). The
  world also exports its `paintings`, what the app painted for the host's
  tests. A host without these tools answers and asks none of it.

**Secrets.** A frame's first byte is the length of its head, under 64, and two bits that say how
secret the frame is: `0x80`, it holds a secret (a `secret-text` that is not empty, a `password`,
which are the only shapes a secret has here), and `0x40`, one may follow (a `window-requests` whose
`masked` is true). Whoever records an instance for a bug report goes by these alone, so an app in any
language, with any framework, sets them on each frame it sends: be-wasm-ops does by what the frame
carries. An app sets `masked` in what it asks for each window that shows a field a secret is typed
in, a masked one or not, from the frame that field appears in until it is gone.

Ids and access levels come from be-wasm-ops (`ids`, `access`), which the type-module world uses too, so an id has one shape everywhere: a
uuid is its 16 bytes and a hash its 32, each under the alias of what it names
(`block-id`, `block-type-id`, `commit-id`, ...), and a number one side hands
out is an alias named `<thing>-id` (`screen-id`, `child-id`, `view-id`).

It exports `app`: `resource editor`, one open editor instance, whose drop closes
it, and whose content the app holds by a grant (An editor's content, below). The editor reads what happens to what it edits (`editor-event`) from its
`editor-events` watch, one list in order. Two of those ask it
to do something, make a creation's block (`commit-creation`) or generate its
artifact again (`regenerate-artifact`), and it answers with a call
(`creation-committed`, `artifact-regenerated`) once it did, reading on
meanwhile: only closing, or dropping its watch, refuses what it was asked. Newer
settings to generate an artifact with take the place of any before them: the
answer names the settings it is for, and one for older settings counts for
nothing.
`app` also exports
the screens and their configure, `draw`, whose answer is the frame,
description, and shutdown. Everything an editor asks the host to do with a
block is one call, `blocks.act`, with a `block-command`: undo, redo, history,
its artifact, unlink, delete, move, reorder, place, restore, a version control
command (`version`), `share`, `leave`, `close-editor`, `set-parent` and
`define`; only `create-block`, which names a block that does not exist yet, is
a call of its own. Shapes shared by several
interfaces are in `types` and `accessibility`, which mirrors AccessKit.

A value the app follows is a watch: a method that answers `Watch<T>`, a stream with room for one
item. Most tell a value as it is now, and again once it changed; some tell only what happens once
they are open (input, an editor's events, show requests, a captured chord). What comes before the app
asked past the last item is kept at the host, folded into one with what comes after it, until it does. What has
a rule by which two changes make one is a watch; what must all arrive (a replica's messages, a
fetched body) is a `Stream`, whose room is for sixteen.
Input is a watch: batches for one screen that the app has not taken yet
merge, whatever the app draws with: a pointer's (the mouse's, a finger's, the pen's) move
takes the place of the last one it made since anything but a move came, unless the
screen's window requests ask for every sample; a scroll straight after one in the same unit
adds to it, a zoom straight after a zoom multiplies it, and modifiers straight after the same
ones are left out; everything else is kept, all in order. A command, a screen
reader's action, or something that happened to an editor (`surface-event`) keeps the batches
before it and after it apart. Where a drag hangs over a view of an editor takes the place of
where it hung just before, and keeps the `items` that said if it says none; where it is dropped,
and that it left, are kept. A watch of a list
of events has a merge rule that keeps it bounded: show requests keep
each request once, at its latest place, and an editor's events the latest of each
kind that a later one replaces (`EditorEvent::queue`). What a host channel carried
is never replaced; it waits in the block stack until the editor took the events
before it.

The host handles the calls an app makes in the order it made them, whatever
interface each belongs to: one heard while the host draws a frame waits for the
next frame together with every call after it, so a `create-block` is done before
a `read-plain-file` or `fetch` the app made after it. Only what a frame
itself carries (its layout, `frame-needed`, paintings) is taken at once.

## An editor's content

Two hosts serve an editor. The one that runs the app opens it, shows it and hears what it tells
its shell (`shell.tell`), on the app's own connection. The one that keeps the blocks serves its
content: `blocks`, `host-services`, `network`, `debug` but the paintings, the extensions, and of
`shell` all but `tell` and the block types. The app reaches it by a grant (`be3:sandbox`'s
`held`), and what they say to each other passes no one else. An app needs no more than what
follows, whatever draws it.

**Opening.** The host makes the app an `editor` (`editor.constructor`) with the name of its
`grant`, which the app holds by then.
The app:
1. starts `held.constructor` with that name, on its own connection. The call is not answered: it
   is what the editor's other calls are made under, and it ends when they do;
2. calls `shell.opening`, its parent that `held`, which answers what to open: the block or the
   dialog, its view block, whether it may be edited, and the blocks the account's settings on this
   device are read from (`opening.settings`), so an editor that reads settings reads them all at
   once rather than each to learn of the next.

`opening.instance` is the number both hosts say the editor by in the records of the app's one frame
loop (its screens, input, states); no call takes it. The app draws the editor once it has the
`opening`, and until then, though its screens may come before, answers a `draw` with what else it
shows.

**Reading.** `shell.tell` is made with the `editor` as its parent. Every call of the interfaces
above is made with the `held` as its parent, or a
resource made under it (a replica's `send`): that is how the host knows which
editor asks. One made anywhere else is refused. The app numbers its ops, those under every
`held` with the rest, so no two editors' ops are ever the same. The host answers and starts
nothing: what it has for the editor the app reads from its watches.

**Opening anew.** The host may end the `held` `canceled`, and with it all that is under it. The
editor is still open, and the grant still the app's: what it opens as changed, such as from
joining its block to viewing it. The app drops what it made under the `held`, and takes both
steps of Opening again, with the same name.

**The view block.** Where the viewer stands in the block (a scroll, a caret, what is open) is no
part of the block: the editor keeps it in its view block, which it reads and writes as any
content, whatever draws the app. It holds entries of the app's own, each a value under a key: the
kind of thing it is, by an id the app chose, and, where the editor keeps that kind of several
blocks, the block it is of. The last write of an entry stays, and no write of one changes
another. So editors that share a view block, or two devices, keep what each wrote. The host
opens one view block in as many editors as it likes, and each hears what the others write.

**Closing.** The host drops the `editor`. The app sends all it has left to say of the editor's
content, such as an edit not sent yet, without waiting for answers to what it sent before, drops
the `held`, and only then answers the drop. Then the
host takes the grant back, once the content's host was given all the app sent, so the last edit is
kept. A grant taken back earlier ends the `held` `denied`, with all that is under it: the editor
is closed or its host gone, and the app starts no other. So how the `held` ended says which it
was, and nothing depends on when it did.

**Placing a block it made.** An app may make a block and place it as a child in one pass. The two
reach different hosts, in either order, so `child-placements.after` names the op of the last call
of the editor's that made a block. The host opens the child once the content's host took that call.

## The host and the app

The accepted handshake carries the theme the host is drawn in, which is what
an app's own interface follows, so an editor looks the same as the host it is
embedded in wherever it runs.

The protocol has no version and the handshake checks none: the host and its
apps are built together, so a change to a function needs no bookkeeping. A
call the other side does not know is answered `unsupported`. The app checks
the order of what the host asks of it (no screens before the handshake, input
only for screens it was given) and stops
when it is broken; the host gives an app a few seconds to say hello and to
shut down, and stops one that takes longer.

Input events carry pointer, touch, wheel, key, text, focus and zoom-gesture
input in the screen's own logical coordinates. A screen given the keyboard hears whether
a key or a press did so (`focus-visible`): its focus shows a ring only after a key. Touch input preserves the
device, finger, lifecycle phase and optional normalized pressure. The host
also sends the primary-pointer events synthesized by its window integration;
a receiver that handles touch directly suppresses those duplicates. A pinch
or trackpad zoom is its own event, carrying the factor the view is asked to
grow by; a wheel turned with the zoom modifier held stays a wheel event, which
the receiver reads as a zoom of its own. Consecutive moves from one touch
coalesce to their latest position and pressure. Consecutive zoom gestures
coalesce by multiplying their factors.

A press made in one screen keeps that screen's input while it is held, as an
operating system keeps a press with the window it began in. While it is held
its positions stay in the holding screen's coordinates, inside its rectangle or
not. While the pointer is over another screen of the same app, each pointer
event also names that screen and the position in its coordinates (`over`), so a
drag carries across an app's screens; over none of them the host sends
`pointer-left` once.

A back gesture - the system's back button or swipe, or a Back key - is an
input event of its own, carrying its phase: started from an edge, its
progress, cancelled, or invoked. It is not sent to the screen with the focus.
Each frame report says whether the instance has something to go back from on
that screen, and the host sends the gesture to the last screen it drew whose
report said so, unless the host's own interface takes it first. With no such
screen the gesture is left to the platform.

A screen's input goes out at the start of the host frame that received it,
before the host lays anything out, and it is routed against where the screen
sat and what covered it the last time the screen was drawn. The host has that
much of its own frame left to spend, so an app answering promptly is drawn
into the frame that delivered the input rather than the one after it. A screen
the host did not draw last frame is sent nothing.

Opening an instance carries the account and organization its block client speaks
for, and the id of the client the host itself is: a per-installation
identity a block that stores one setting per client - the settings block -
resolves against, which the instance's own tunnelled client cannot supply
because the host opens a fresh one for every runtime.

An editor instance reaches the content of its blocks through `blocks`'
`replica` resources: frames the host relays unread, in order and
back-pressured both ways (a stream window to the editor, a window of unanswered
`send`s from it), between the instance and the block's replica
(projects/be3/guides/blocks/apps.md, "Content on the app protocol").

An app may edit several block types, and every opening of an
instance names the block type whose editor it is for, which is how the app
picks the editor to run: the block's own type, the type of the editor whose
template is being made, or the type of the block an artifact was generated
from.

A manifest may declare an editor for every block type (block type "any"),
which the app runs for any type no other editor of its own names. One block
type may have editors in several apps; the host's catalog lists each editor
by its id (`editor_id` of its app's id) with the block type it edits, or the
nil type for every type. A child placement, a request to open a block and a
request to show one may name an editor; the host opens the block in it when it
edits the block's type, and otherwise in the type's built-in editor, the first
app found that names the type.

Every block is made from a template the app's manifest declares, and an
instance opened to make one is opened as a creation instance instead of on a
block, naming the template it makes: it has a client of its own but no block,
and shows nothing. The host asks it to commit, and
the instance creates the block through its own client and answers with the
block's id, or with why it could not be created; the host then opens the block
it was given. A template made of a file (`template-descriptor.file`) needs no
instance: the picker asks the host for such a file (`import-blocks` with the
block type), which makes the block.

An instance shown as a dialog (its frame's `dialog` is set, which an editor
asks for by placing a child with `dialog` set) gets the whole area inside the
card or sheet, with no padding and no title bar of the host's: it draws the
title, the content and the actions, and reports the height it wants as its
content (the host passes the size it got as the frame's, and how much of its
bottom is covered as `bottom-inset`). Nothing in the instance's own tree
blocks anything around its dialog, so the host says as `modal` whether the
dialog blocks everything else it shows, and the instance tells assistive
technology that the dialog is modal only then. Escape, back and a press outside it go to
the instance first, so a form with unsaved changes can ask before closing: the
editor showing it calls `dismiss-child`, the host sends the instance
`surface-event.dismiss`, and the instance answers with `close-dialog`, which reaches the
editor showing it as the child's `child-status.answer`. Whether an instance answers
is decided up front rather than by waiting: it says `editor-state.handles-dismiss`
while it can, and until it does the host answers a `dismiss-child` for it at
once with `dismissed`, as it does for an instance that stopped.

An editor whose block type generates dynamic artifacts is also opened on an
artifact: an instance with a client of its own, the artifact's block and the
opaque settings the host stores on it. The instance answers with the block the
artifact was generated from and a short description of what the settings
produce, or with why they cannot be read (`editor-state.artifact`), as the
settings stand. The host gives the saved settings as `editor-context.artifact`;
the instance's settings view edits its own copy, which the host hears only once
the user applies it (`shell-message.apply-settings`) and then stores on the
artifact. An instance opened to show the settings
(`opening-kind.artifact-settings`) writes nothing; the one opened as
`opening-kind.artifact` makes the artifact, again whenever its source changes. A
regeneration request carries the settings to rebuild from and is answered
exactly once, after the instance has written the artifact through its own
client, with success or with why it failed.

Every block id a call carries is in the instance's own scope. An instance
whose block sits inside a version control checkout names the blocks of that
checkout by the ids their content stores, which are the same in every checkout
of the same history, and the host translates them to and from the blocks it
actually holds at the boundary, in both directions and for every call. An
app never sees the translation and needs nothing to take part in it.

An editor of a repository or a checkout asks the host to act on it with a
`version` block command naming that block: adopting a block as the tree to
version, saving the working change with a description, bringing the branch's
changes in, switching, making a branch or a checkout, combining another branch
in, resolving a conflict by taking one side or keeping the block as it is,
undoing any recorded operation, and forking, pulling or pushing an upstream in
the same organization. The host answers an instance watching the status of
its block, when that block is a repository or a checkout, whenever it changes: whether
it is busy, the last error, the branches, the working change and what it
changed since its parent, whether the branch has moved past that parent, the
history, and the operation log.

An editor instance may ask for the cursor shown over one of its views,
which only the host can put on the window. The request names what the cursor
means rather than any one toolkit's spelling of it, is sent only when the
cursor changes, and is honoured only while the pointer is over that view.

An editor instance may report the area its text input occupies and where its
caret sits inside it, in the view's own logical coordinates, which is what an
operating system's input method needs to place its candidate window. Only the
host can tell the window that, and it maps the area through the placement it
last drew the view at. The host sends the composition back the other way, as
input events of their own alongside the text it already delivers: an input
method turning on, the text being composed, the text it settled on, and its
turning off again. Whether what has the keyboard is a text with a caret, typed into or
only read, is said beside it (`caret`): the editors around it then leave it the
chords that move by a word, Alt+Left and Alt+Right, which otherwise go back and forward.

Presence is block data like any other and carries no messages of its own. All
of it - the coarse "someone is looking at this block" entry as much as the
cursor - is published and read on the one block client the app owns, the
same client it reads the block through. The host publishes none of it, and no
other app reads it for a block it is not itself drawing. That single client
is what makes presence add up: a block's entries all carry one identity per
person, so a reader can join a colour to a cursor, and the server never returns
to a client the presence that client posted, so a user is never among the
people their own editor shows them.

An instance may also speak to the other clients in its block's live session
directly: it sends a payload on a channel (a uuid naming what the payload
means) to one client, by the id presence carries, or to all of them, and the
host relays it sealed with the block's key, as it relays the session's own
traffic, so the server cannot read it. What other clients send it arrives in
order, as peer messages naming the client and the channel. Nothing is kept:
a message reaches the clients in the session when it is sent, and an instance
that was not open, or a client that has left, never hears it. The terminal
block is built on this; its host machine shows a presence entry of its own,
and the bytes between it and every viewer travel as peer messages.

The only thing the host owes an instance about presence is whether its block is
currently being viewed. The framework answers that by publishing and clearing
the viewing entry itself, and passes it on so an instance knows when to start
and stop publishing a cursor; an instance that wants no cursor of its own
ignores it. The framework also draws the people viewing the block from the same
client, and asks the instance to reveal one of their cursors when the user picks
that person out, which only the instance can do because only it knows where in
its own content that cursor is - an in-process call on the host, not a message.

An editor instance may be asked to replace one of the blocks it references with
another - a copy the host made of a block being edited in two places at once -
which the host cannot do itself for a block type whose references live inside
its own content. The request names the block to replace and the one to put in
its place, and is answered exactly once with whether the instance made the
change. An instance that answers that it did not leaves the host to make the
replacement through the block's own structural edit.

An editor instance may ask the host to open another block in its own tab.
The host decides whether to honour the request; it is not answered, and a
request for a block the host cannot open is discarded. The request may name
the block the instance opened it from, which is what tells the host that the
block was reached through a reference held by that container rather than on
its own, and a place in the block (`search-location`: a search hit's document
and matched words), which the host hands the editor that shows the block as
`editor-event.reveal` once it is open.

The request may also ask for a page (`open-request.page`): the block in the
editor it names, which is shown whether or not it edits the block's type.
A page either lies over the page the request was made in, in the same tab, or
has a tab of its own. Going back from one that lies over another shows that
other again, still open, and asking for one that already lies beneath goes back
to it. An instance needs to know nothing of tabs for this: it asks, and is
opened, shown and hidden as any other.

The instance that draws the window rather than a block - the one the host
opens on the workspace's own interface block - is where those requests end up:
the host hands it every block it is asked to open, its own included, as a
request of its own carrying all it was asked with, along with the child of that
instance the request was made in, or in something placed in it; absent when it
was made in none. Nothing answers it; the instance decides where the block goes,
since it owns the tabs, and the child is what tells it which of them the block
was reached from.

One that numbers what it asks for (`open-request.lifted`) opens nothing yet: an
instance is dragging that out of itself, under the same number
(`drag-start.opens`, below). The instance that owns the tabs says which tab it
is in its dock's declaration (`dock-declaration.lifted`: the number, the tab, a
title and a glyph) - the one that shows it already, or the one it will be - and
opens it as that once it hears `dock-tab-event.open`.

The host tells every open instance which block the user is looking at - the
block of the tab that has focus, absent while none has - along with the chain
of containers that block was opened through, innermost first. It is sent when
it changes and whenever an instance opens, which is what lets an editor that
lists the organization's blocks mark where the user is. The instance that owns
the tabs reports it the other way, with the same call: only it knows which
tab has focus, and the host passes what it says on to every other instance.

An editor instance may drag something out of itself (`shell-message.drag`):
what it is as clip items, as a copy of it would give them, a label, where it
lies in the view, and the pointer that holds a press in that view. The host
takes the pointer over, cancelling the press, and carries it from there over
any editor, drawing the label beside the pointer except over the editor it
came from, which draws it itself. Once it is carried no more the host says so
(`surface-event.drag-ended`), and whether another editor took it, or the root's
dock, which may have the session open it. The editor may take back what it
dragged, when that is gone. If it can be opened, the editor numbers it
(`drag-start.opens`) and asks for it under that number (`open-request.lifted`)
as soon as it is lifted, before it leaves the view, so that the session's dock
knows its tab once it does; and says when it is let go of, but where the
session opens it. The root's dock then has places for its tab, at the edges of
panes and among the tabs of their bars, ahead of the editors there: dropped on
one, the tab moves there or, if it is not open, its place is kept until the
owner's declaration has it, or has neither it nor what was lifted.

An editor instance may ask the host to act on one of the blocks it draws: to
share it, to replace an occurrence of it inside a named container
with a copy of its own, to take it out of where it is listed, to move it from
there into another block, or to place it under one. These are structural edits
an instance cannot make for itself, and the ask to share, which the
host passes to the instance that draws the window to show its own dialog for;
each names where the block is listed - the root, the blocks with
no parent, or a container - and whether it is listed there as a reference
rather than as a child, since that decides whether the block's own parent
moves with it. None of them is answered.

The same request carries three more the instance that owns the window needs,
for blocks it is showing rather than drawing: to rebuild a block's dynamic
artifact or to unlink it from the source it was generated from; to hold a block to no more access than a named
level, which is what shows a block as an account with less access would see
it; to reveal one client's presence cursor, which only the editor of that
block can scroll to; and to close a block's editor, which is what a tab
closing means to the host. The host takes `close-editor` only for the editor's
own block or a child it placed, or from the shell. A `leave` asks the person
to confirm in a dialog of the host's that names the block from the host's own
graph; a second `leave` while one is asked is ignored, and the confirm leaves
only the block the dialog named. A `share` while the shell's share dialog is
open is ignored, and that dialog's actions touch only the block it shows. None
of them is answered either.

An instance may ask the host to tell it about the dynamic artifacts of the
blocks it names, which the host answers with, and repeats whenever any of it
changes: for each of those blocks, the block it was generated from, the block
type that generated it, what its settings currently produce, why they cannot
be read, and whether it is being rebuilt. Only the app that made an
artifact can describe it, so the host keeps that instance open for as long as
a block is watched and answers on its behalf. Each watched block is a watch of
its own; dropping the last watch on a block closes the instance describing it. Another
instance shows a block's artifact settings: an instance places a child showing
them, as a dialog, whose status says whether the copy being edited differs
from the stored settings and summarises what it would produce. The settings
instance draws the dialog and its Apply and Cancel, and answers with
`close-dialog`; the editor showing it commits that child to store the copy
when the answer is `accepted`, and closes it either way.

The instance that draws the window may ask the host who can open a block,
answered once with the people the account may share it with: whoever already
reaches it and the account's contacts in the organization, never the rest of
its members - their account, email, name, whether they administer the
organization, whether they made the block, the access granted to them on it if
any, the access they end up with and whether they still wait for its key - or
with why it could not be listed. It may grant one of them a level of access to
a block, which reaches the host before any request the instance makes in the
same turn, so a listing asked for after a grant includes it, and it may ask for
a contact link carrying a grant of the block, answered with the link or why it
could not be made. A grant is not answered; the instance lists the block again
to see it, and lists it again when the account's contacts, a value the host
publishes to that instance, change.

An editor instance may ask the host to choose a file for it, which only the
host can do on every platform the host runs on. The request carries the filter
the picker offers and is answered exactly once, with the file the host read,
the picker the user closed, or why the file could not be read. Requests are
identified per instance and may be outstanding together.

An instance the host resizes - one embedded where the user drags its corner,
which the manifest's resize mode allows - is told the size it was given, in
its own points. Only an editor whose block records its size answers by
writing it; the rest ignore it and keep reporting the size they want.

Files the user drags onto a view from outside the host reach the instance the
way what another editor drags does, as a copy of a `be3/files` item: it names
no files while they hover, and with the drop each file's name, its size and the
part of the instance's block the host stored it as. Only the host can read a
file on every platform, so an app never sees a path.

Only the host can read the clipboard on any platform. Each frame an editor
instance reports the kinds of paste its focus takes (text, images), in the
order it prefers them, and the host pastes the first of those the clipboard
holds into the focused instance as a paste event of its own rather than as
ordinary typed text: text, split into pieces under the text limit, or an
image's name and bytes. The host pastes on the paste shortcut it sees itself,
and when an instance asks it to paste, as a menu's Paste does.

An editor instance may ask the host to play the audio in one of its blocks,
which only the host can do: an app has no sound device on any platform, and
an audio file is far larger than one call should carry. The request names the
block rather than its bytes, which the host already holds through its own
client. The host answers with what its player is doing - whether it is
playing, where it is, how long the audio is once it knows, and why it could
not play - and repeats that answer whenever any of it changes.

An editor instance may send HTTP requests through the host, which is the only
network an app has: an app runs with no sockets of its own, and its block
client already reaches the server through the host's connection. The shapes
follow a browser's `fetch`, the narrowest host. A request is a resource the
instance opens with the whole request (method, URL, headers, body); the host
answers once with the response's status and headers, whatever the status, or
with why no response came, and streams the body as it arrives, no further
ahead than the instance's credit, so no limit applies to its length. A body
that stops arriving ends with why. Dropping the request aborts it. The host
adds no credentials of its own and knows no outside service. It refuses a URL
that is not https, or whose host name is not one the app's manifest names
(`"*"` names every one), as an ordinary failure rather than a protocol error.
In a browser CORS applies, as it does to the page.

An editor instance may ask the host to open a link in the system's browser, or
in a new tab on the web. A browser blocks a tab opened long after the press
that led to it, so the web host then shows the link for the person to press.

An editor instance may read the files its app was staged with, which are
read-only data the build lays out beside the host rather than anything an
organization holds: an app has no file system of its own on any platform. It
may ask for the list of those files, answered with every path relative to its
data, and for one file by that path, answered with its bytes or with why they
could not be read. An app reaches only its own data; a path that is not a
plain relative path is refused as an ordinary failure.

An editor instance may ask the host to hold the pointer still and hide it, so
an editor that looks around a scene reads motion rather than a position. Only
the host can do that: the window is its own. The request says whether the
instance wants the cursor held, the host holds it while any instance does and
lets it go as soon as none does, and an instance that closes lets go with it.
While it is held the host reports raw pointer motion to the focused instance
alongside the events it already sends, since there is no position to report.

An editor instance may ask the host to put something on the clipboard, which
only the host can reach: the app's own ui context has no window under it. It
says that it copies as it starts to (`shell-message.copying`), under a number of
its own, and what it copied once every representation of it is rendered (`copy`,
with that number), which the host puts on the clipboard unless an editor started
another copy since. A paste comes back the other way as a paste event.

The host describes its registered block types once per app runtime, before
the first editor instance is opened, so an editor can name and illustrate
blocks it only holds a reference to. Each description carries the block type,
its display name, the codepoint of the host's icon font, and which of the
host's structural edits - adding, deleting and replacing a child - blocks of
that type accept.

The host reports what is dragged over a view that holds an editor instance's
content (`surface-event.drag`) in the view's own points: as it moves, with what
the keys held make of a drop (move, copy or link), once more when it is dropped
there, and once with nothing when it left. It names what is dragged as it comes
over the view, not again while it stays, and not at all to the editor it came
from. The instance says whether it would take it there
(`editor-state.accepts-drag`), which only decides the cursor the host shows; a
drop is delivered whether or not it was accepted. The instance does all of what
the drop does, a move's removal included, and answers it
(`shell-message.dropped`) in the frame it hears it in, with where it put it or
that it did not take it; what was dropped glides there, or back where it came
from. Until an answer the host shows it where it was let go, or until the next
press lets go of it.

An instance draws its views: each a surface of its own, named by a `view-id`
unique among the instance's views, and placed by exactly one placer, which
the view's `view-placement` names. View 0 is the instance's main view, the
frame it is edited in. The host asks for every view another placer places
with a screen request (`screen-request.view` and `placement`) and sizes it:
`parent`, placed by the instance's placer as part of where the block is (its
main view, its preview, its artifact settings, the `parent-view`s a manifest
lists in `views`); `dock`, placed by the root dock as the body of one of the
instance's own dock tabs, bars or dialogs, or of an empty pane (a
`dock-tab-path` names that body by its view id); and `host`, a window the
instance opened or a further display. A view can also place itself against
its parent view, as a menu hangs from its button: an anchored view
(`anchored`), which the host never asks for. There is one way for an instance
to create a view, whatever places it: in the frame that creates it, the
app lays the view out, paints it as a screen it numbers itself from 2^63,
lists that screen in its layout before the commit, and reports it in the
commit, so a created view costs no frame; how it is placed decides what the
host does with it: a window (`window-request.open`) the host places and from
then on asks for, an anchored view (`frame-report.anchored`) the app keeps
placing itself. The host numbers the
views it asks for other than the main view from the top (the preview 2^63,
the artifact settings 2^63 + 1, the view on further display `n` 2^63 + 1 + n);
the instance numbers the views it makes itself, never 0 and below 2^63.
Screens, frame reports, child placements, input, child statuses and
`view-stopped` all name a view. A host that shows a desktop on several
displays shows the main view on its first display and a view placed by the
host on each further one, numbered from 1 in the order it lists them. A
screen request may say the host shows the windows the app opens from it
as windows of its own (`windows`). The app then opens each window itself,
as it creates any view: in the frame that opens
it, the app lays the window out at the size it wants and paints it as a
screen of its own, which it numbers from 2^63, lists in its layout and
reports in the same commit as the `window-request` that opens it (`open`,
naming the view the window will be, that screen, the view it opens from and
a placement: at the pointer, at a point of a view, or where a `host-place` the
host gave says, and a `level`: `above` keeps a window such as a bar in front of the
app's `normal` windows; the app opens the view again to change it). A window is always a window of its own; what points back to
where it came from (a menu, a picker, a popover) is an anchored view. The host shows the window from that
screen in the frame that commits it, where the placement says, moved back
inside its bounds, and from then on asks for the view with that same screen,
placed by the host, whose size, scale, `host-place` and `origin` (its corner
in the one space the host places the app's windows and views in, sent too for
the views windows open from) are the host's answer,
whose focus arrives as input, and whose going away closes it; the app
draws the screen as it opened it until the host's screens name it or it
closes the window. The other requests, `begin-move` and `begin-resize`, which
hand the pointer to the host until the press is let go, `raise`, `resize`,
`place` (put it, at the size it has, where a placement says) and `close`, each
name the window's view. be-host says `windows` for every
main view it shows and, where it opens no windows of its own, draws each one
over its own window at the point asked for, moved back inside it, or shrunk
to the room below that point when there is enough. Without `windows` the app draws its
windows inside the screen. The main view is the whole rectangle an editor is
edited in, and an instance has at most one; the app lays its own toolbar
row, sidebars and content out inside it, in one pass of one context. The host
says, per frame, whether the instance owns the chrome bands this frame, where
its content goes inside the main view, and the trail of editors it sits
under. `frame-chrome` says which. `drawn`: the instance draws
its bands, and the bars its dock declares show. `none`: it draws its content
alone, as an editor embedded in another one or an instance presenting does; its
bars are empty and show nowhere. `held`: a child of it draws them instead, for
as long as it has the frame; the instance draws its content alone, and keeps its
bars declared with what is in them, so they are back in the frame the child
leaves, however late the instance answers. Whoever draws an instance's dock
hides its held bars: the instance itself where the dock hasn't joined the
root's (`dock-message`), all of them, and the host where it has, those that lie
over the page. Its bands stay there, as the page would move without them.
An instance told it owns the chrome and given no content rectangle fills its
own content band, which is what a tab of its own means.

Docks cross apps the way windows do: one root dock, the outermost, holds
the only dock state and draws every tab bar, splitter and drag; a dock nested
in it only declares its own tree and draws its tab bodies (`dock-message`,
`dock-update`, records at the end of `types`, the second told as a `surface-event`). An instance
that places a child in the body of one of its dock's tabs names that tab
(`child-placement.docks`); the host then requests the child's frame with
`screen-request.docked`, and the child's dock declares itself
(`dock-message.declare`, a `dock-declaration`: each tab's `dock-tab`, with a key
that names it for good, and what the root shows of it: a `notice` in place of
its title, a `picture` in place of its glyph (named after what it shows, its
pixels sent only where the dock's declaration before had no picture of that
name), the `group` whose windows the user steps through together, and whether it
`may-fullscreen`) and draws no
chrome. Where the tabs are is the instance's layout tree, below. The host splices each declaration
into its placer's, naming its tabs through the child
(`dock-tab-path.via`) and prefixing their keys with the tab's key and the
child's block id (`dock_prefix`, `DockDeclaration::splice`), up to the root's
own dock, which no other hosts: only it hears its docked children's declarations (`dock-update.child`) and requests
(`child-request`, whose paths are the child's), and hosts them (`dock-message.host`, `event`). The host
splits what the root hosts back down (`DockHosted::own`, `DockHosted::child`),
so each docked instance hears only its own tabs (`dock-update.hosted`) and what the user does with them (`dock-update.event`). The
root places a descendant's tab body as a child showing `child-content.dock-tab`
with the full path, and the host shows the owner's view of that body there,
placed by the dock,
only for tabs the owner's `dock-hosted.visible` lists, and for the bodies a
declaration names that are no tabs: a `dock-dialog`'s (which the root presents
as it presents its own dialogs, a card hanging from the dialog's parent and
pointing at it, closing it with a `dock-tab-event.close` of the dialog's `tab`; a small form
of a tab body's own is no dock dialog, its owner draws it as an anchored view
of its own), a pane's `empty` view, which the root shows
while the pane holds no tab, and a `dock-bar`'s. A bar belongs to a tab
(`owner`) and shows while it does, floating over an edge of its body or in
the band along that edge beside it, at its start, centre or end
(`dock-bar-edge`; the bars docked on one edge share its band side by side), or
popped out (`dock-bar-placement`). A bar with no `owner` belongs to the
declaring dock itself: the host splices it in as a bar of the first tab of the
dock that takes the hosting tab's place (where the hosting tab's own bars are
lent, `DockDeclaration::splice`), the root gives a child's to the tab hosting it,
and each level hears its own back with no owner again (`DockHosted::own`,
`own_dock_bars`). Such a bar names the display it is for by its name (`display`,
none for the first), and the bar of the first display it starts
out placed as (`like`); the layout says which it was moved to (`dock-placed-bar.home`, `display`). The root gives its body the `size` the owner
declares, measured as the owner last laid it out along the bar's edge, keeps
the band it is in shown while the owner says something it opened from it is
`open`, and
the dock's `dock-arranged` says where each bar is and whether it is hidden (`bars`;
a hidden bar takes no room and is not drawn). Its owner draws the
grip too: placing it is a `place-bar` request, hiding or showing it a `hide-bar`, and dragging it a run of
`move-bar` requests with the pointer in the bar body's own points (`move`,
then `drop` or `cancel`; while the pointer is over another view of the owner,
the owner maps the position it hears there back into the bar's view through
the views' anchor spaces), which the root carries as a drag of its own, showing the bar
as it would lie dropped there: `dock-hosted.carried` names the bar and that place, for the
owner to lay it out by, until the drag ends or nothing would show it. It is no part of the
layout, which only the drop changes, so nothing saves it. Each bar popped out has a window of its own, placed from the corner of the pane
that shows its tab, and a dock's own from the corner of that dock. What a layout tree does not say, `dock-arranged` does:
the bars' places, how a compact dock is arranged and which bands hide. Each instance hears its own
(`dock-hosted.arranged`) and asks for one it saved with `arrange`. An
instance asks for the floating window of one of its tabs to be hidden, snapped
or at a rect of a display with a `place-window` request. The dock the root hosts
itself hears where its windows are (`dock-hosted.windows`), what its own bars
leave of each display it is over (`areas`, each with the display's number and
name), and which display the pointer is on (`pointed`), whatever
is under it there; a dock joined in place of one of its tabs hears none of
these, so moving a window tells the apps docked in it nothing. Every dock hears which of
its tabs the user was last called back to (`called`). The host keeps a docked
child open while its placer places it or holds the tab it was placed in: hosting
the child's dock (`dock-hold.hosted`) or showing the tab's body itself
(`placing`), until it lets go (`released`) or, itself docked, no longer declares
the tab. Letting go of a child whose tab shows closes it, wherever its placer's
dock is itself hosted, and placing it again opens it anew; one let go as its tab
is hidden stays. So an editor in a hidden tab, with a dock of its own or not, is
there when the tab shows again. Until then its screens stay at their last size and the
host tells it that nothing shows it (`editor-shown.hidden`): it still hears
what is new, for its tab's title and its dock, but animates nothing and asks
for no frame of its own, and it paints once it is shown. A tab closes when its
owner stops declaring it. Every view offers its own commands and its
own menu of them: an instance says a view's as its `view-state` (`actions`, and
`menu`, a tree that names them), and whatever shows one runs it with
`app-input.run-action`, naming the view and the action. The host gives the root the
state of each spliced tab's view as that `dock-tab`'s `view` (a declaring
instance leaves it empty), whatever level the tab's owner is at; the root shows
its menu on the tab's bar. A root running one of a tab's and a placer running
one of its child's say so the same way, `shell-message.run-action`, naming the
tab or the child; the host finds the view and calls its app, so the owner knows
which tab asked (and presents what the command opens, such as its command
palette, over that tab's body, not in its frame).
`run-action` carries `anchor`, in host coordinates, the control pressed to run
it, where that stays in sight: a button of the tab's bar, but no menu's row, nor
a key or the palette, which carry `none`. A view the action opens may hang from
it and name it as its `trigger`, so that a press on it closes nothing: the action
comes again with the same `anchor`, and the app closes the view. With `none` what
it opens points at the tab that shows the view, or the rect a parent placed the
editor at when it has no tab, which reaches a view as `frame-spec.anchor`, in the
view's points (`none` when nothing of it is visible, as in a fullscreen tab: that
opens at the top centre of the frame).
A docked child whose dock the host spliced (its frame is not shown) asking
for its details (`details`) reaches its placer as a `child-details`, as if
from its frame's bar.
A docked instance's layout tree says where its tabs lie. It is a flat list of
nodes (`dock-tree-node`), each with an id, the node it is in (`parent`), its
place there and what it is: a tab, a stack of tabs, a split, a floating
window, or a view. A tab's body is what is in it: its view, or a stack or
split of more tabs. The owner names its nodes as it likes, the same across
runs; one the user made is numbered by the root. Ids are the owner's own: the
same id in two instances' trees is two nodes. A tab the user moved out of its
owner's dock stays a node of its owner's tree, whose parent is then a node of
an instance further out (`dock-parent.up`), so what a tab belongs to does not
depend on where it lies, and the owner's saved tree puts it back.

A tab whose hold is `over` (`dock-tab-hold`) has a stack for its body whose tabs are pages over one another, as a
folder gone into lies over the one it is in: from the first, which was there
before the rest, to the last. The root draws no bar for that stack. It shows the active page
alone, names the tab after it and has a Back in the tab's row, which makes the
page before it the active one. Pages after the active one were gone back from: the root
tells their owner to close them (`dock-tab-event.close`), once each, and they stay in the
tree, out of sight, until it does, however late. One that may not close says so beforehand with a
false `dock-tab.back-closes` (or `dock-tab.closable`), and stands beside as a tab of its own instead. An owner lays a page over another by adding it to the stack
after that, or by such a stack in place of the page's view where it lay alone.
A `dock-tab` may also say the places above what it shows (`path`: a title and
a glyph each, the outermost first), which the root shows before the tab's name
where there is room, or in the list of what is open on a phone. A pick of one
is `dock-tab-event.go-to`, with its place in the path, and the owner shows
what it named, or ignores it where that is gone by then. With no `path`, the root lists the pages beneath and goes back to the one
picked itself. An app may ignore all of it, with no page over
another and no path.

Both ends hold the tree and change it with the same message, a `dock-edit`:
the nodes added or changed, whole, and the ids of those gone. The owner sends
its own (`dock-message.edit`), and hears the root's of its tree, one for each
thing the user did that changed it (`dock-update.edit`). The root hears of
the trees in a docked child's dock, that of the child and of each instance
joined within it, as `joined` (with all its nodes in the first `child-edit`),
`child-edit` and `left`, and changes them with `dock-message.child-edit`; the
host passes each to whoever is at the other end. An edit that leaves a node
without its parent, or in itself, or in a place its parent has not, is
refused whole and said so once in the log. An edit says how many of the other
end's it was made with (`against`). The root's stand. One of the owner's is
dropped if it touches what the root changed since, with those the owner made
on top of it before it heard, and both ends work out the same without being
told; an owner that works what it declares into the tree again after each of
the root's edits loses nothing. Whichever end holds a tree of the other's
answers what it hears once in a while, after 16 edits it made none of its own
on top of, with an empty edit whose `against` says how many it has: the owner
keeps what the other may not have, to make it again on what it hears, and may
then forget the rest. `be_sdk_api::OwnedTree` and
`be_sdk_api::HeldTree` are the two ends. An owner saves its tree's nodes as
they are, and starts from them by sending them as its first edit.

Popping a tab out keeps the root as the placer of its body: the root holds
the only dock state, so it draws the popped-out window's chrome (its tab
strip, the grab bar that moves it, the drop targets that dock it again, its
tabs' menus and locks) as a window it creates as it creates any view, in the
frame that pops the tab out, and places the tab's body in it
(`child-content.dock-tab`), so the owner's view stays placed by the dock
whichever app owns it, keeping every feature it has, and only its size
changes. An instance popping out a view of its own that no dock places opens
a window for it the same way.

An editor's features belong to the view that holds its content, not to view
0. That view is the one whose frame report gives `content` (insets); a view
holding none of the editor's content, such as a bar of its tools or a window
of its own, reports `none`, and so does a docked main view whose content is in
a dock tab. The host hands the camera to the view holding the content
(`editor-shown.view-frame`, `change-view`), shows a child that takes the frame over (an
`active` or `live` child placed without `own-frame`) over that view, and says
whether the instance's chrome is drawn through that view's `frame` (a dock
view holding the content is requested with one; the chrome of a docked main
view counts for nothing). A child placed in a dock tab's body with
`own-frame` joins the dock (`child-placement.docks`); a child placed anywhere
else, such as a card on a canvas, draws its dock itself. A main view that is
not docked still declares its dock, and a child that takes over the frame of
a docked instance's tab keeps its stage there, drawn over that tab's content,
while its bars join that tab's pane, over the page. Of the instance's own bars
the root goes on showing those in a band, but for one whose key a bar of the
child's has, which takes its place, and the rest are back as the child lets the
frame go (`DockDeclaration::splice_bars`; a phone's dock has no bands); the host says so with a `hosted` of only its
bars (`DockHosted::frame_child`), and the child draws its bars itself again
when that turns `none`. A child of such a child that takes its frame over
takes the place of its bars the same way. A docked editor's
tab view's menu is its frame menu, or the menu of the child that took its
frame over, after the tab's own items; the menu a placer reads as
`child-status.frame` is the state of the view holding the child's content. A root showing a joined group of one bare pane in place of the tab
that hosts it shows that group as the tab: the tab's title, icon, lock and
close, and the bare pane's tab's menu followed by the hosting tab's, and so on
outwards where groups are joined in one another. A joined group of more panes shows the
hosting tab's menu on its own tab, and each of its tabs its own menu alone.

A frame surface is transparent wherever its owner does not paint, so whatever
the host draws beneath shows through there. The app publishes, with every
frame that laid it out again, the content area it laid out, as insets from
the frame's edges (or `none` where the view holds no content), and the rectangles it painted and the rectangles its
floating overlays took, in the frame's own logical coordinates. The host works
out the view it hands a pan-and-zoom editor against the content area those
insets leave of the frame's current size, so a frame resized since the
editor last drew is handed a view for its new size in the same frame. It
delivers no pointer input over the parts of the frame the instance did not paint, and composites the frames of
one tab bottom-up: every frame's painted area first, then every frame's
floating rectangles, so a menu opened by an editor underneath still falls over
the frame above it. The two passes are cut into disjoint rectangles, so no
pixel is blended twice.

Anchored views carry what points back to where it came from (menus and their
submenus, popovers, tooltips, the selection toolbar, small dialogs opened from
a control) and sheets attached to an edge out of the view that opened them,
with no round trip; the host draws each above every view. A screen
request may carry an anchor space (`screen-request.anchor-space`): `to-host`, which
maps the view's points to host coordinates (the host window's logical points)
at the camera the request lays it out against, and `bounds`, the rectangle in
host coordinates where views anchored to it may go: the host window for a
trusted app, the app's own box for a confined one. `insets` is how far the
host's screen goes on past each side of `bounds`, under what covers its edges (a
phone's bars, its keyboard): zero at a side the bounds stop short of. A child's bounds
never exceed its parent's, and a screen requested without an anchor space
anchors no views. An anchored view is a screen like any other, which the
app creates as it creates any view: in the frame that opens it the app
places it, anchored to a rectangle in its parent's coordinates or attached to
an edge of the bounds (`view-anchor`), lays it out against the bounds
(flipping, sliding or shrinking it to fit; one attached to an edge against the bounds
and the insets around them, keeping what it holds clear of those), numbers its screen from 2^63,
lists that screen in its layout with a surface it configured itself, paints
it, and commits its report with that frame. The report says how it hangs
(`frame-report.anchored`: its parent, the view the screen request was for or
another anchored view of the instance for a submenu, its anchor, and its
rectangle in host coordinates), and every report of it repeats that; the view
closes when the app's layout no longer lists its screen, and with it the
views hanging from it. Everything else is the screen's own, in its own points,
which are host points from its rectangle's top-left corner: what it painted,
where it takes input (`floating`), its accessibility
description, which the host places where the view is drawn and leaves out of
its parent's, what it dims beneath itself (`frame-report.scrim`, in host
coordinates), and its child placements (`child-placements.view` naming it),
which the host places in host coordinates, ordered against the view's pixels
by their `layer`, clipped to the view and its bounds and hidden by no
occluder; a child's own frame appears one frame after the view that holds it.
The app lays an anchored view out and draws it at full size in host
points, so a menu opened in a view shown at half size is as large as any
other menu, at the screen's raster divided by `to-host`'s scale, in pixels per
host point: the host window's own density, whatever the view's zoom, since the
screen's raster already counts it. The host draws anchored views after every
view, in the order they opened across every view of the window: each one's scrim, filled
over everything beneath, then its `painted` rectangles from its surface; it draws nothing of
one outside `painted`, and the commit that opens one draws it in the same host
frame. When the view a chain hangs from moves, the host moves the chain
rigidly by the difference between the `to-host` it shows that view at and the
one the frame was laid out against, so a move alone need not send the app
a new `to-host`: the host may keep sending the origin it sent last while only
the origin changes, and sends where the view now is with the next input it
gives the view, or once the app commits a frame with anchored views hanging
from a view laid out against an older origin; a view attached to an edge of the bounds hangs from the
bounds rather than from the view, so a move leaves it (and what it holds)
where it is; a pan of the view's camera does nothing to them, and the
app repositions or closes them on its next layout. The host hit-tests
anchored views before any other view, over their `floating` rectangles, the
one opened last first, and input that lands on one reaches its own screen in
its own points; an app takes input for any screen it opened itself and
ignores input for one it has closed since. A press outside a chain of anchored views marked
`dismiss-on-outside-press` (a view and those hanging from it) closes the
chain: the instance hears the views in `input-batch.dismissed` of the screen
the chain hangs from, before that batch's events, and the press still reaches
whatever it landed on, except a press on the view's `trigger`, the control
that opened it, which closes nothing: that control's click closes the view. A press on a menu closes only the submenus hanging
from it. A view marked `keyboard` gives the instance the keyboard while it is
open, or, when the view holds a child, gives it to the first child placed in
it instead, and the instance does not take it while such a view is open; and one marked `blocks-owner` keeps presses on the view the chain hangs
from from its content.

A popup that embeds another editor is an anchored view holding a child
(`child-placements.view` naming the anchored view): the instance that asks
lays the view out, draws its card and beak if it has one, and places the child
in it, whose own pixels appear one frame after the view. That is how an
instance asks for a block (the picker, below), renames one
(`child-content.rename`, run in the editor whose manifest accepts `rename`,
opened as `opening-kind.rename`, which says it is done with `close-dialog`,
arriving as the child's `child-status.answer`) and shows the host's menu
(`host-panel.menu`, which the host draws and reports done the same way,
its size as the child's intrinsic size). The instance marks the view
`keyboard`, so the child takes the keyboard when it opens and gives it back
when it closes. A screen may also ask for the keyboard in its window requests,
as an app does while a layer of its own traps the focus, and asks on the
screen that layer is in. When several views want the keyboard - screens that
ask and children given it - the host gives it to the view opened last, and
when that one lets go, to the latest of the rest, so which one holds it never
depends on the order their requests arrive in. A press outside the view closes it and removes the child,
which closes the editor in it. On touch or a phone the instance instead
attaches a bare view to the bottom edge of its bounds and has the child fill
it; the host tells a child placed in a view attached to an edge that it is a
sheet (`open-picker.sheet`, `open-rename.sheet`, and the host menu it draws
itself), and the child draws the sheet.
In the browser, where an app draws in a worker of its own, the page gives
that worker one canvas over the whole host on its first anchored view and keeps
it; the worker draws each anchored view's `painted` rectangles into it where
the page says, the page clips the canvas to the app's bounds, and the
canvas of the app that opened the newest one is on top.

A frame report may also carry press claims: a set of modifiers, a rectangle
and, where only one of the pointer's buttons is meant, that button. While every
one of those modifiers is held, a pointer press inside the rectangle belongs to the instance itself, not to the children placed
under it there: the host delivers that press, its drag and its release to the
instance, and none of it to the child (another editor, or a program's
window). A window manager written as an app claims the windows it places
this way, so a drag with the modifier held moves or resizes the window rather
than reaching the program inside it, and a dock claims the mouse's back button
over a page it goes back from. The claims of an editor nested in another
yield to the claims of the editor around it.

It also names where a press leaves the keyboard: a press gives the view it lands
on the keyboard, except inside those rectangles while another view of the same
app has it. A tool bar in a view of its own names itself so, and pressing its
buttons neither takes the caret from the text they act on nor closes a phone's
keyboard.

Selecting or leaving a child moves neither the content of the instance that
placed it nor the view it holds. The instance that draws the chrome also
draws the trail back out of it, and reports that the user asked to leave; the
host then hands the frame back to the parent.

An editor may be given a preview screen as well as the frame it is edited in.
The host maps that screen onto whatever quad it paints the block on, so the
editor fills it and lets the host place, rotate and fade it. An instance may
also report the shape of its block, which the host holds its preview to; it is
a request in the same sense as the embedded size below.

The host owns pan and zoom. Wherever an editor's content has a view of its
own, the host works out the rectangle that content goes in and tells the
instance, in the logical coordinates of its frame, along with the scale it is
showing that content at; the editor draws its content there and keeps no zoom
or offset of its own. The scale is what an editor with a world of its own
rather than a picture of a known size needs, since the rectangle alone says
how much of the world is on screen but not how large a unit of it is, and it
is what a zoom readout reports. An instance moves the view only by asking -
pan by a distance, zoom by a factor about a point in those same frame
coordinates, or fit - and the host answers by moving whatever viewport the
instance is being shown in, which may be a tab of its own or a canvas the
block sits in. An instance never told where its view is fills the content it
is given at a scale of one.

Wheel, pinch and middle- or space-drag over an instance's viewport belong to
the host, which reads them once for the outermost view they fall in: a gesture
over a block being edited inside a canvas moves the canvas, not both. An
editor leaves those gestures alone and turns only a gesture of its own into a
request.

An editor instance may report the size it would like to be given wherever the
host embeds it. It is a request, not a constraint: the host may embed the
instance at any size, and falls back to its own default until an instance
reports one.

An editor instance may embed other blocks' editors inside one of its screens.
A frame that changes them carries, for that screen, an ordered list of the
children it placed and the occluder rectangles declared between them, all in
the screen's own logical coordinates. A child
carries its own identifier, what it shows - a block and its block type, a panel the host draws itself, or a window of a
program the host runs - the rectangle
and clip it was placed at, the radius its corners are rounded by, whether
it composites below or above the instance's own pixels, and whether the host
should draw it as a preview, a passive editor, an active one, or a live one.
Occluders are ordered against the children: a child's interactive area is
its rectangle minus every occluder declared after it, which is the same
subtraction that decides what the host draws over it.

A child placed below is cut out of the instance's own surface, which is
cleared transparent, so the host composites the child's editor under the
instance and anything the instance draws after the child covers it again. The
host clips a child with corner radii, one for each corner, to its rectangle with
those corners rounded, on the GPU, so a child shown in a rounded card does not show its
square corners past the card's edge. A
child placed above composites against the instance's pixels instead and cannot
be drawn over. The host draws the children below a view, then the view,
then the children above it. Under all of them it fills the view with
`frame-report.backdrop`, the opaque color the app clears the view to, so a
cut-out shows that color rather than what is behind the view before its
child draws, after the child goes and wherever the child leaves it
uncovered; a view that shows what is behind it through its cut-outs (an
editor that took its placer's frame, around its content) reports none, and
a turned or faded view is given none. Until the app reports a frame of a
view, the host fills it with the backdrop the instance last reported for
another view. A painting is never stretched: the host shows each
frame at the size it was painted, from the view's top-left corner, so while
a view is resizing ahead of the app the painting is cropped or falls
short at the right and bottom, and the children, occluders and input method
area that frame carried are placed in its own coordinates from that corner,
unscaled. Only a zoom the host renders a view at - a pixel density sent with
its screen - scales them, and then by the one sent at the frame's serial. A
child the placement says follows the view is moved from the view sent at that
serial to the one the host is showing, so a child keeps up with a pan the
app has not drawn yet.

A screen also carries its raster: the pixel density the host draws it at,
which its pixel size counts. It differs from its scale where the host shows
the screen larger or smaller than it lays it out at, as a panel in VR does. An
app lays out at the scale and paints at the raster, so a change of raster
alone moves nothing; until a painting at the new raster arrives, the host
shows the last one at the same size in points.

A child the user has selected, or one an instance declares as the whole of
what it shows, becomes a frame owner of its own: it is handed the same frame
as the instance that placed it, takes over every chrome band, and draws its
content at the rectangle the placement gave it. Its parent is told for that
frame that the child holds its chrome (`held`), and keeps its content exactly where it was, so
selecting a child moves nothing. Handover is always a replacement: a child's
chrome is never nested inside its parent's, and the framework, not the app,
draws the trail back out.

A placement may instead declare that the child owns a frame of its own, which
is a frame laid out inside the rectangle the placement gave it rather than the
one the instance was given. The child draws its own chrome bands there and
begins a trail of its own, and the instance that placed it keeps its whole
frame, including every band, since nothing was handed over. That is what lets
an instance put several editors on the screen at once, each with its toolbar
and sidebars over its own part of it, which is how the workspace's own
interface draws a pane of files beside the block being edited. The two are
exclusive: a child that owns a frame of its own never takes the frame it was
placed in.

A child that owns a frame of its own may also be given the framework's top bar
over it (`child-placement.top-bar`). Whether editors lay out as on a phone is
not the placer's to say: the shell tells the host (`set-phone-layout`, heard
only from the shell; workspace-ui says so while its dock stacks), and the host
tells every editor it shows (`editor-shown.on-phone`).

The panels the host draws itself - its debugging panels - are placed by the
instance that draws the window, never by the host: the host asks that
instance to show one, and draws it wherever a child places it.

The windows of the programs the host runs - on Linux it is a Wayland
compositor - are placed the same way. The host tells the instance that draws
the window every window it has whenever that changes: its title, its program's
id, the window it belongs to if it is a dialog, and the size it drew itself at.
The instance shows a window by placing it as a child, and the host draws the
program's surfaces there, tells the program the size it was placed at, and
gives it the input that lands on it. A window the instance does not place is
not drawn. The instance asks the host to close a window, and the window stays
listed until its program closes it.

A block pick may name a place for what it makes: the top level or a block. The
picker then asks for a name and lets the user choose the place as well, and
the block is created there under that name; the answer says so, and the app
only opens what it was given. A block chosen from the ones that already exist
is never placed by the picker, and the app places it as it would without a
place.

The host answers with a status per child: what its editor says of itself
(`child-status.state`, the same `editor-state` it published, with the size it
wants or, placed sized to its content, the size it took), the state of the view
whose chrome is drawn in the placer's frame (`frame`), and what only the host
knows: whether the block could be opened at all, whether the pointer is over it,
whether it is being given input, whether its own editor is live or only
previewed until it is asked for, which of rotation, aspect ratio and
pan-and-zoom it allows, how it may be resized, and why it is unavailable when it
is. A status also carries what any child may say about itself for the tab, chip
or header its placer shows it in: its title, icon and group (the children of one
app, which the placer cycles together), whether its program stopped answering
(`unresponsive`), what the host wants said about it now (`notice`), and counters that count up each time it asks to be brought forward
(`raised`, the placer shows its tab) or asks for attention (`rung`, the placer
flashes its tab). A block editor reports none of these yet; the host fills them
for a program window. A child reports its status only while it is placed, so a
placer that hides a window child keeps it placed with the `hidden` mode: it
takes no room, the host draws nothing of it and treats the window as placed
nowhere, and its status keeps arriving, so a raise or bell of a hidden window is
heard. Any other child placed hidden is unavailable. A placement's `fullscreen`
says the placer shows the child full screen, `close-child` says the person asked
to close it, which closes a program window and does nothing yet for any other
child. A placement's `keyboard-ask` is the serial of the editor's latest ask
that the child take the keyboard, growing with each ask the editor makes of any
child: at the layout commit that carries a serial above every one the host acted
on for the editor, the host moves the keyboard to the view that shows the child
carrying the highest, at once, without waiting for the child's app, if the
keyboard is within the editor's views and no view that takes the keyboard is
open (projects/be3/decisions/keys_are_never_held.md); that, or the keyboard the
host gives the view that shows the child, gives a program window the keyboard. A
program window placed nowhere, or only hidden, is suspended. A block already
open above the instance is refused, so an editor cannot be nested inside itself.
The host bounds how many children of one view it will run as editors and falls
back to preview rendering for the rest.

A placement may also carry the size the parent is giving the child, which the
host passes on as the size the child was resized to (`editor-shown.size`), and the rotation and opacity
to draw a preview child at, which is what lets an editor with a world of its own
lay a block out at an angle or fade it. Rotation and opacity are the host's to
apply to a picture it draws; a child it runs as an editor is drawn upright and
opaque whatever the placement says.

A child with a view of its own asks to pan, zoom or fit that view like any
instance does, and the host hands those requests to the instance that placed
it rather than acting on them: a canvas turns a block's request to fit into
fitting that block in the canvas's own view. An instance that ignores them
leaves the child's view where it was.

A child drawn as a preview is a picture the host draws rather than an editor
it runs: the instance declares the child as a preview and leaves a hole for
it, and the host composites the block's own preview into that hole, clipped
to the rectangle the child was placed at.

The host owns input routing. Nothing is delivered to a child until the
instance publishes it as active, so an instance keeps the clicks over its
passive children; while a child is active the host stops delivering pointer
input over the child's interactive area to the instance. Keyboard and text
input go to the innermost active editor, and the cursor comes from the
innermost editor the pointer is over. Promotion to active is the user's, so
the host takes it away again when the user presses Escape or clicks outside
the child. A live child is the instance's own content rather than something
the user promoted - the whole of what the view shows - so it is given input
from the moment it is placed and the host never takes that away.

An editor instance chooses a block by placing a picker as a child
(`child-content::picker`), which is what lets an instance acquire a child
without waiting for one to be dragged in. The child carries the filter - the
name of what is being chosen, the block types that may be chosen, empty for
any, the blocks never to offer, whether the picker opens on the templates the
host offers, and where to place what it makes - the location new blocks are
made in when the filter places none, and whether to lay the picker out for
touch, as sheets filling the child's rectangle, rather than as a menu and a
card sized to their content. The instance places the child in an anchored
view (above) hung from the control that asked, placing the child sized to its
content (`child-placement.fit`, below) with the room the card may take and
sizing the card around the size the picker reports, or in one attached to the
bottom edge of its bounds filling them for touch; it frames the child with its card and beak while the
picker says it is as large as a card (`view-size.card`, `child-status.card`), and a press outside the view
answers the pick with none. The host runs the child in
the editor whose manifest accepts `pick` (the workspace's `picker`), opened as
`opening-kind.picker`; that editor reads the block graph for itself, so the
instance that asked never sees what the picker browses. The picker answers once with
`shell-message.picked`: the block chosen or created and whether it was an existing
block linked rather than a new one, none when the user cancelled, or why the
block could not be made. The answer reaches the instance that placed the child
as that child's `child-status.picked`, and the instance then removes the
child, which closes the picker. While it makes a block a picker says that it
answers a dismissal itself (`editor-state.handles-dismiss`): the instance then
closes it with `dismiss-child` and keeps the child until it answers.

The picker makes new blocks by placing a child of its own that shows a
template being made, named by its editor and template from the catalog the
host sends with the block types. The child's status reports the creation's
progress - uncommitted, working, then the block it made or why
it failed - and the picker asks the host to make it, under a parent and with a
name, by committing the child.

What is so, rather than what happened, travels as a value and never as a message
that replaces the one before it. An instance says what it is now as one
`editor-state`, with a `view-state` for each of its views, in a layout commit
(`layout-commit.editors` and `views`), each only when it differs from what it last sent.
The first `editor-report` of an editor since it opened is always sent, even when all of it
is as the default, with `opened` set: the host then forgets what it heard of an earlier
opening of the same instance (one closed and opened again between View and Join) and of its
views, and takes a view that has said nothing since as its default. An editor of a block sends it
once its content is in: until then its placer shows the child as opening, and with it all the
editor said. An app that sends only
differences, without that first one, leaves the host with the old state;
an app of no screens answers a `draw` with such a commit too. The host relays
an editor's to whoever placed it as it is, in that child's status. The other way, the
host says what holds of an editor (whether it may be edited, shows
its user's presence, where the focus is, whether this device hosts its block,
the settings of its artifact) as one `editor-context`: in its
`opening`, and after that from its `editor-context` watch, whole and only the
latest. How it is shown (the view of its world, whether it is presented, the size
it was given) comes with the screens it is shown on, as `screen-request.shown`.
What is left to `shell-message`, `editor-event` and `surface-event` happens once.

What an editor edits and how it is shown reach it as two streams: the first from
what serves it over its grant, the second (its screens and input, with
`app-input.surface`: a drag over it, a dismissal, its child focused or asking for
its details, the end of its presentation) from the host that shows it. Nothing
orders one against the other. An editor the host shows nowhere has only the
first: it is given no screens, and what it tells a shell (`shell.tell`) is
refused as `denied`.

An editor instance may ask the host to present it: to give it the whole window
and show nothing else of the host, which is what a slideshow or a video played
back full screen wants. It says so as `editor-state.presents`. The host owns the
answer and says it as `editor-shown.presenting`, to every instance shown within
the one presented too, since it may refuse; when it ends it, as the user does with
Escape, it sends `surface-event.stop-presenting`, and the instance presents no more. A presenting instance is a frame owner
with no chrome bands, so it draws its content the same way either way; only the
size it is given changes.

An editor that lies in a world its placer pans, as a block on a canvas does
(`child-placement.follows-view`), or within an editor that does, is told
`editor-shown.on-canvas`. Everyone sees the same amount of it: it shows text at
its usual size, whatever the person's text size (`preferences.text-scale`).

An editor instance may report named duration and count measurements under a
named performance group, through the `be3:debug` extension's `performance`. Durations are measured by the app and sent as
nanoseconds; the host only collects and displays the reported values. Reports
are informational, require no response, and may arrive independently of a
rendered frame.

Neither peer polls the other: an app runs beside the host - a thread of its
own natively, a worker of its own in the browser - and either side may
send at any time.

Every host call that changes what an app lays out against - the screens,
which carries each screen's size, scale, raster and frame, and a view - is followed by
a configure carrying a serial, one higher each time, which says the host has
sent everything up to it. An app answers no configure: each frame it commits
names the last serial it had received when it laid out, so the host knows
which of the states it sent the frame was built from. The host keeps the
states it sent by serial and forgets each once a frame names a later one.

A frame is two commits with the same serial. The layout commit carries
everything an app laid out together: the size each view used, its frame
report, its window requests - cursor, input method area, intercepted keys and
the rest - its child placements and occluders, and what its docks say. The
app sends it through `laid-out` as soon as the frame is laid out, before
it paints anything, so the host can place the children and send their
apps their new sizes while it paints. The present commit, the answer to
`draw`, follows once the frame is painted, with how long the app wants to
wait before being drawn again and the surfaces it presented. Every draw has
exactly one of each, the layout commit first, even if it is empty. A
`frame-needed` the host hears after it sent the `draw` and before the layout
commit is met by that frame: an app that needs another after it, such as one
whose framework asks for a repaint as it lays out, says so after the layout
commit. It says whether the frame is for something another app
asked of it (`for-another-app`), which the host has it draw before it shows the frame it has. Each part of the layout commit
is present only for a screen it changed; one a frame leaves out still holds
at the frame's serial, since an app lays out again every instance whose
host state changed. A frame may move children without painting anything, and
may paint without moving any.

The host counts the first frame drawn after it sent input as the one that
answers it: keys typed after a press wait for that frame, as it may move the
keyboard. A frame that has not yet taken in all the input it was sent sets
`input-waiting` in its present commit, and the host counts the next frame
instead, for up to four frames in a row, so an app that always sets it cannot
hold an answer for ever. An app that never sets it is answered by every frame.

`put-away` tells an app that its host goes to the background, where it asks for
no frame, or closes. The app takes in what it was sent, as a `draw` would but
painting nothing, sends what its editors hold back to send later, and answers
once it sent it all.

The host decides when an app draws. An app paints only when the host asks
it for a frame, and never on its own: when a call changes what it shows, or
something inside it wakes it, it says a frame is needed and waits to be asked.
It says so once and not again until it has painted, so an app that hears
about a pan sixty times before it can draw once paints one frame carrying all
sixty rather than one frame each. Every published frame carries how long the
app wants to wait before it is drawn again, absent when it wants nothing
further, and the host holds that request until the delay comes due. The host
asks at the start of its own frame, along with the input it is routing, since
input it delivers is a change the app will want to show. Only one request is
outstanding at a time, so an app that draws more slowly than the host is
asked again only once the frame it owes has arrived, and an app animating
without any delay is drawn once per host frame rather than as fast as its
process can run. A request left unanswered for a second is asked again. An
app the host is not drawing is asked for nothing.

A placer can draw over a child's edges, as a dock's bar floats over its page:
`child-placement.insets` says how far in from each edge of the placed
rectangle, and the host hands it on as `screen-request.insets`, in the child's
own points. The child fills its whole view, its background and what scrolls or
pans running on beneath what is drawn over it, and lays out what is read and
pressed clear of it. The placed rectangle and the child's size do not change
with them. A preview is given none.

A host may draw an effect, such as glass, beneath what an app shows, over everything behind it.
`screen-request.effects` names those it offers, under the view itself (a bar floating over a page)
and under the views it anchors. Where the app would fill a pane of one of them it leaves its surface
clear, and `presented-frame.effects` says what each screen painted lies on: slabs, bottom first,
each an effect's name and its panes, a rectangle and corner radii in the painting's pixels, the plain
colour to show where the effect is not drawn after all, and parameters only the effect's renderer reads.
They belong to the picture painted: the host shows, keeps, replaces and drops the two together, so a
picture shown while the view is resized lies on what it was painted for. They lie under all the view's
children and go no further than the view shows. Of an effect it is not offered the app paints
the plain colour itself.

A child can be placed sized to its content: `child-placement.fit` names the
most room it may take. The host asks the child's view for that room with
`screen-request.fit` set, and the child lays the view out once at the smaller
of the room and its content, lists its screen at that size in its layout,
draws it, and reports the size it took as the view's `view-size` in its
layout commit. The child's pixels decide: it sizes its surface at that size
times the raster, rounded up, and reports the size as those pixels over the
raster, and the host takes the surface the child lists as the size it asked
for, so a fractional scale never leaves the two a pixel apart. The host takes that size as the child's intrinsic size at once
and shows the child's painting at its own size from the placed rectangle's
top-left, clipped to that rectangle, never stretched. Size flows from whoever
owns it: for such a child the hold is reversed, so while the child is drawing
in a frame its placer is asked only once the child's layout commit has
landed, and the placer then lays its card out around the size the child took
and paints once. A placer that wants another size changes `fit`, which
configures the child, and the child shows that size from the next frame.
`editor-state.intrinsic` is for children placed at a size their placer
chooses, such as cards on a canvas, which only take the size as a hint.

What the person does, on its screens and by a command or a screen reader, reaches an app through
its one `input` watch, in the order they did it. The app pulls it,
while `draw` is pushed, so a draw could otherwise overtake input the host
sent before it and the frame would show it a frame late, or not, depending on
timing. The host therefore asks for a draw only once the app has taken all
the input queued for it: while input waits for room in the app's
`input` watch, the draw waits too, and the frame waits for both.

An app paints at most once per host frame. A change that reaches it after
the host asked it to draw in this frame, such as a resize a later round of
layout gives it, waits for the next frame, and the view shows the frame the
app last drew, cropped, until then. So that this happens rarely, the host
asks an app to draw only once whatever places it has laid out in the frame:
the host itself, when its own layout is pending, and a placer app it has
asked to draw, until that placer's layout commit has said where its children
go. The placer of a view is the instance whose child placement shows it.
Since an app draws all its instances at once, two apps can place each
other (one's editor placing the other's picker, say); among the apps
drawing in a frame the host then keeps the edges into the earliest opened
instances first and drops whichever edge would close a cycle, so in a cycle
the most recently opened child is asked without waiting for its placer.

A host frame runs in rounds. The host asks every app it is drawing at
once and waits on all of them together; when a commit's child placements
change another app's view, the host lays out again and sends that app
its screens, a configure and a draw request within the same frame, and waits
for it too. Dock messages in a commit work the same way: the updates they
give another app (a bar a child moved, a tab it declared) reach that app
in a later round of the same frame, so if it has yet to draw in the frame it
draws with them, and if it already has, it gets them before its next draw. The frame stops waiting once no app owes it anything or its
deadline passes: the display's next present less the time the host itself
needs to composite and submit, so the wait never runs past what the screen
can show in that refresh. A child that answers in time is shown at its new size in the
frame its placer resized it in; one that does not is shown at the size it last
drew, cropped rather than stretched, until a later frame picks it up.

The host shows whatever the app has committed by the time it finishes
building its own frame. Which surface each view is drawn from is settled then
as well, against the layout that arrived with the frame being shown, so an
app that republishes its layout mid-frame is never drawn through the
placements of the one before it.

Every screen an instance is given is a surface of its own, the size the host
asked for, so a screen that grows, shrinks or goes away leaves every other
screen's surface as it was. Which surface a screen is drawn into is the layout
the app publishes: a screen keeps its surface for as long as it is shown,
and a surface whose screen is gone is released. A frame presents only the
surfaces whose screens changed, and the damage it reports names the screen
each rectangle falls on.

An app never learns where its pixels live. It asks its host for a render
target and draws into an opaque texture, which is the host's own
natively and the worker's offscreen canvas in the browser. Which surface each
screen is drawn into is the layout the app sends whenever its screens
change, and the host shows each screen's texture until another frame presents
it. A frame that presented anything counts its presents, which is how the host
matches the damage it reports to the textures it took in, even when it skipped
some of them. No pixels and no native
graphics resources cross the connection.
