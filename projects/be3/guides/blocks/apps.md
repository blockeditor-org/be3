# Blocks on the app protocol

Part of the block stack (projects/be3/guides/the_new_block_stack.md). How an editor reads
and changes blocks through the host. The protocol is the `be3:app/blocks`
interface (`be_sdk_api::blocks`); every call is made under the
editor's resource, so the host knows the instance and closing the editor ends
what it opened. The host side is projects/be3/guides/blocks/host.md; the replica the editor
follows is projects/be3/guides/type_modules.md.

## Content on the app protocol

An editor is an endpoint of the block's replica ("Editors are endpoints" in
projects/be3/guides/type_modules.md). Everything about a block's content crosses through a
`replica` resource the editor opens per block: its own (on its first frame) and
each block it watches. `replica.frames()` streams host-to-editor frames,
back-pressured by be-wasm-ops credits; `replica.send(frame)` is answered once
the host took the frame, and the editor keeps at most a window unanswered (the
rest wait in be-sdk). A frame is an encoded
`be_sdk_type_guest::editor::ToEditor` or `FromEditor`, relayed unread between
the instance and the replica.

- App to host: `Operate { gesture, operation }`, `Gesture { id, gesture }`,
  `Break`, `ShowPresence`, `SendToPeers`, `Resend`, `Read` (below). Gestures
  are named by ids the instance picks, and an edit names the gesture it was made
  in, or none (projects/be3/guides/blocks/host.md, Undo).
  An instance's first word on a block is `Resend`, whether it follows the content,
  shows itself or listens, as the replica answers any
  attached editor with a snapshot: the first to follow the content takes that one
  if it is still on its way, and any later one asks for its own. The host
  attaches the instance at that word, with `editable` from `be_host_stack::access`
  (attached again when that changes, and its `EditorContext::editable` changes): the
  account's access, read-only too while a discard's mark holds
  (projects/be3/guides/blocks/host.md).
- Host to app: `Snapshot { content_type, bytes, length, session, unsettled,
  applied }`, where `length` is the whole stored form's,
  where `applied` counts operations *this instance* sent that the snapshot
  holds (taken or refused, and across replicas reopened under it), which is
  how an app tells its own unacknowledged edits from others': `EditorMirror`
  drops that many from the front of what it sent, counting from what it was
  told landed, and rebuilds its view on the snapshot with the rest on top;
  `Operations` (each a `be_block_content::Landed` marked `mine`, each with
  `unsettled`: `On` top; `Beneath`, a peer's operation beneath this device's
  unsettled ones, which become `local`; `Under`, a local edit made while a
  tentative layer is held, here or a peer's, beneath the last `above` unsettled
  edits, which stay on top; `Relaid`, no edit, what is unsettled laid again as a
  peer's held layer leaves or is told whole, projects/be3/guides/type_modules.md, Peers
  preview held layers); `Lacking` (below,
  "Sending"); `Presence`;
  `PeerMessages`; `Range`; `GestureEnded { id, cancelled }`, the replica ending
  one of the instance's gestures, which `EditorMirror` answers with a cancel.
  The replica tells it after what landed before, and drops what the instance
  sent in the gesture after, unanswered, so `EditorMirror` stops showing those
  edits when it hears and lets them go once an answer passes them (each still
  counts in a snapshot's `applied`).
- `write-content` writes content outright, since it may name a block nothing
  follows (projects/be3/guides/blocks/host.md, "Creating and replacing").

On the app side, `editor.content_signal::<C>(block)` is a `ContentProjection` built
on `be_sdk_type_guest::editor::EditorMirror<C>`. `operate` applies to what the
view sees and queues for the host. A `mine` operation coming back only
confirms, and only that this device's replica took the edit: it confirms at
once, before the order numbered it (it is still `unsettled` until then), so
it says nothing of whether the server holds it (below, "Sending"), and draws no
frame unless the replica took it otherwise than it was made; another's
is applied on top, or beneath this instance's in-flight edit
(`LiveEdit::apply_beneath`). Only another instance's unsettled operation
arriving while this one has an edit in flight rebuilds the view. Applying
reports what it touched (`LiveEdit::apply_touching`), and projections run only
when something they watch was touched (projects/be3/guides/reactive.md). `read` answers
`Err(Pending::Loading)` until the first content and `operate` drops edits made
before then.

Another block is read and edited the same way;
the host opens that block's replica on the first frame, read-only unless the
account may edit it, and closes it when nothing holds it. An instance holds one
`LiveContent` per block, since it takes all of the block's updates: every editor
of the instance (an exporter's `OwnedEditor::reading`, a preview) shares the one
another holds. Block data can name a block of
another type than it is held as: asked for so, it reads as failed (`Pending::Failed`),
held by no cache, and the projection held goes on taking the block's updates.
`RelatedContent::<C>::following(editor, memo)` follows whichever block a memo names (a
database view follows its database and schema). Revision previews and blocks
still uploading are answered with a host-made `Snapshot` with no session
state. An exporter reads its source through `OwnedEditor::reading`, an editor
on a block not its instance's own, and an artifact instance writes what it
made with `Toolkit::replace_written` (projects/be3/guides/apps/editor.md, "Exporting"). `be_sdk_beui` re-exports `be_block`.

### Reading a range

A type that loads only its first part (`be_block_content::Loads::FirstPart`, such as
`Blob`) leaves the rest of its stored form
in the store: every replica and every editor's `Snapshot` hold
only that part's bytes, and `Snapshot::length` says how long the whole is. An
editor reads the rest with `LiveContent::read_range(offset, length, done)`,
which sends `FromEditor::Read { token, offset, length }`; the replica answers
`ToEditor::Range { token, result }` from the parts it holds, unsaved ones
included, and the type module's `read-part` host call for the parts it left in
the store (projects/be3/guides/type_modules.md). `FromEditor::PutPart { token, bytes }`
goes the other way: the replica puts the bytes as a part of the block and
answers `ToEditor::PartPut { token, result }` with its ref, for an operation
to name (projects/be3/guides/type_modules.md, "Parts named by hash"). Offsets are into the whole stored form.
A blob editor uses `ContentProjection::payload()` instead, a signal of the
payload that reads it once per snapshot (so a header edit reads nothing) and
holds what a host-made snapshot already carried.

### Signed logs

A type with a signed log (projects/be3/guides/type_modules.md, "Signed logs") is appended
to and read through the same projection: `ContentProjection::append(bytes,
along)`, which the host signs as the app's (only the type's own app may
append; another app's append is refused), with what goes along
with it (`be_block_content::Along`: the push it announces, the entry it takes
back), `read_log(from, limit)`, `log_size`, `log_gaps`, `log_unread`,
`log_page_unread(places)`, and `with_log`, which
reads the latest entries heard or read (up to `editor::LOG_HELD`, and all from
where it paged back to) in the log's
order, each with who signed it. The newest (`from` none) are those the device
kept, at once; what the server has past them follows as what is appended later
does, the newest page alone where that is more: `log_gaps` names the places then
missing between the entries held, for the app to offer reading. `log_unread` says that the
newest cannot be read: the device kept none of the log, or what the server has past what it kept
keeps failing. They come by themselves once they can be read. `log_page_unread` says that a page asked
for from one of `places` could not be, as offline: it is asked for again. What is sending is `with_kept`: the entries
this device appended that the server has not taken, from its own appends and
from what each read tells (`LogPage::kept`, which the host reads from the
device's outbox), so it survives the editor and the host opening again; what
is not appended is `with_refused`, until `dismiss_refused`: the device keeps
what the server refused (`LogPage::refused`, and pushed as a drain refuses
one), so it survives the editor and the host opening again too, and
dismissing one lets the device let go of it. Each moves the
revision. In be-sdk-beui the projection's wrappers track the revision.

### Sending

An editor that shows what is still sending sends `FromEditor::FollowLacking`
(`ContentProjection::lacking`), again with each snapshot; the replica then
sends `ToEditor::Lacking`: the edits made on this device that the server lacks,
each as its operation's bytes (none past 1 MiB), so the editor maps them to
what they made, whichever editor made them. (A type with a signed log shows
what is sending from its log instead: "Signed logs", above.) The first answer
has them all (`reset`), later ones what was added or failed and the ids the
server now holds. The replica records every edit made on this device, followed
or not, and keeps each until the server holds it (`be-sdk-type-guest/src/lacking.rs`):
- until the host answers the submission holding it as `held` (an edit absorbed
  into another goes with it);
- numbered offline, or as the server refuses this account's edits (`kept`), until a
  commit holding it is published to the server;
- an edit too large to submit inline goes by its part, so it is followed as the
  others: it waits while its part is put, then until the submission holding it
  is answered (its bytes are not kept past 1 MiB: the editor sees only that
  something is sending);
- one the order passed over (based before a barrier) fails, until the editor
  lets it go: the replica stops showing it;
- in a commit kept in this device's outbox (`publish-outcome.kept`), until the
  host says it `drained`, naming the head a drain published (the outbox
  publishes in order, so every commit kept up to it drained, and one kept after
  stays sending), or with `refused` that it was set aside, as the server will
  not take it: the edit then shows as failed, until the editor lets it go
  (`FromEditor::DismissLacking`, after sending it again or giving it up).

A replica reopened, or opened again after its editors closed, carries on with
what the last one lacked (the module keeps it for the last 64 blocks, dropping
the one carried longest first), and learns from `opening.commits-kept` whether
those kept commits drained, and from `opening.refused-commits` which commits the
server refused that the device still holds. A refused commit stays on the device
after its edit is dismissed, so a replica applies the refusal of each commit id
once (a live `drained` with `refused` always applies, and a replica carries the
ids it applied; it fails every kept or carried edit, not only those of the
refused commits); a commit it did not apply before fails what was kept, and
one it did leaves what is sent after alone. One opened on what this device
numbered offline (`opening.journal-kept`) adds its own edits it replays; a
carried edit is settled by its journal sequence when the journal holds it (by
its bytes only if it has any).

What is not kept:
- A host or type module that restarts loses its list of edits. The host opens
  the new replica with `commits-kept` and `server-head`, the head it last heard
  the server hold: with commits kept, the replica loads that head beside its own
  and follows what the content adds over it as kept until they drain
  (`LiveEdit::unsent_over`, a type's own answer; none by default), when it carried
  nothing from an earlier replica. An edit the server refused no longer shows
  "Not sent", and one numbered on this device alone is followed only as the
  replayed journal says.
- A block carried over the module's 64-block limit loses its edits' status: a
  refused message in it shows as sent.
- A replica reopened after a rejoin lists only what the module carried.

be-sdk-test's `ContentStore::set_online` and `close_replica` drive this in an
editor test.

## State and change callbacks

be-sdk holds app state as plain values and knows no UI framework. An app has one object,
the `Editor` (`be-sdk/src/editor.rs`): a `Copy` name for the editor, which be-sdk keeps until the host
closes it. Its callbacks and the answers it waits for end with it. What an app asks is a method, whose
answer, if one comes later, is an `Asked<T>`; what it reads is a `Live<T>`; what happens is a callback,
`on_...`.

**A `Live<T>`** (`be-sdk/src/live.rs`) is the value now (`current()`) and a callback that it changed
(`on_change(run)`). Taking one has it fetched: one of a block, a query or a search is followed while a
`Live` or a callback of it is held, any other for the editor's life. All of one subject share one
source, so taking it again opens nothing. A read that may not have arrived answers `Ready<T>`.

**A callback** lasts as long as the `Subscription` it returns.

- Set late, it misses nothing: events that come while none is set are kept, and the next one set hears
  them, in order, before the function that sets it returns. Of a reveal, and of a size its placer gives,
  only the last between two turns is told.
- A second one hears only what is told from then on. Each event goes to every callback set, in the
  order they were set. Once the last goes, events are kept again.
- It may drop its own subscription or another's: what is dropped isn't called again, not for this event
  either. One it sets for the same event while it runs hears the next event first.
- It is called in the editor's turn (`Toolkit::begin_frame`): as the app takes in what came, just before
  the editor's frame, or in place of one for an editor that gets none. So a callback never interrupts
  other code of the app, and what it changes is in the frame that follows. The answer to an `Asked` runs
  as it comes, also while the editor is hidden.

Content (`LiveContent<C>`, `editor.content(block)`) has `on_touched`, `on_change`, `on_revision` and
`on_lacking`, which run once per change, after the whole operation, delivery or answer is applied,
inside `pump` and `operate`. A read between frames (`ready`, `read`, `take_projected`) adopts the
updates waiting and asks for a pump (`on_due`) when it took anything a callback announces.

A UI framework adds traits on the same `Editor`. be-sdk-beui's: `LiveExt` (`get`, tracked as any signal
is, and `signal`, a memo), `EditorExt` (`content_signal`, a `ContentProjection`, its frame, what it
shows at a node, its undo and zoom) and `SettingsExt`. `keep(subscription)` keeps a callback until the
scope goes. `get` outside a memo waits at the nearest `Loading` while the value has not arrived.

What only some apps are given is an object of its own, made of the editor: `Shell::of(editor)`,
`Placer`, `Account`, `Agents`, `Desktop` and `StagedFiles`. `Toolkit::of(editor)` is what a UI
framework needs (the frame, the children, the docks, the menus, the drags); an app that uses beui never
names it.

## How an app opens

An app's entry point names an `App` (`be-sdk/src/app.rs`) for each editor its manifest declares.
`App::open` is told what an editor opens as, an `Opening` with the object that kind has: the
`Editor` of its block, a `Creation`, an `Artifact`, what a picker or a rename was asked.
What it returns is kept until the editor closes, so an app that listens to something returns the subscriptions. An editor nothing shows (a
host component, an artifact kept made) takes its turns as news comes (`Toolkit::on_turn`).
`App::views` makes the one `ViewHandler` that draws the views of all the app's editors, as the first
is shown; each `ShownView` names its editor. be-sdk-beui's `BeuiApp<A>` is the `App` of a `BeuiRoot`.

## The region driver

`be_sdk::driver::Driver<R>` is the framework-neutral half of showing views: it
implements `ViewHandler` for any `R: Regions` and is what a framework returns
from `App::views`. It keeps each view's `Surface` (size, age,
offset, reported damage, and on wasm the damage of recent presents so `paint`
repaints only what the target's age needs), the `Frame` accounting (a stopped
framework reports `Stopped` everywhere; window asks go on the instance's first
shown view; only the keyboard's view carries `repaint_after`), and which
editor's view last took input, which the clipboard and the like go through. A framework
implements `Regions` (`input`, `frame`, `framed`, `paint`, `anchored`); beui's
is `ModuleRunner` in be-sdk-beui-platform. Anchored views, floated windows and
scrims stay the framework's.

## The graph on the app protocol

An app follows what the host knows of blocks with one watch, `blocks.watch`,
of a `block-subject`: the blocks a `BlockQuery` lists, their sizes, a block's undo
history, the content at its head, an artifact's state, or its own block's
version status or members (projects/be3/guides/apps/host_services.md, "Naming a block's
members"). It is told the `block-value` of the same name, now and once it
changes; listings come from the host's mirror (`be-host-stack/src/app_graph.rs`).
`owner-offers` lists the blocks offered to the account to own: the host keeps
the ids `Query::OwnerOffers` answers on the mirror (`Graph::set_owner_offers`),
which fetches each one's summary while the query is watched.
On the app side `editor.blocks(query)`, followed while anything holds or reads that
`Live`; be-sdk's `link.rs` keeps one watch per subject
the editor asks for and drops a value that is not of its subject.

On the host side every `be3:blocks` call goes through one dispatcher,
`be-sdk-app-host/src/blocks.rs` (`call`, `ended`, `answers`), over a `BlockStore`:
be-host-blocks' `Serving` (`serving/blocks.rs`, over be-host-stack) and
be-sdk-test's `link.rs` (over its `ContentStore`). The dispatcher keeps each
editor's watches and replicas (`EditorBlocks`): a store offers a `Subject` its
latest value (`EditorBlocks::offer`), and a waiting watch is answered it only when
it differs from what that watch was last answered. A host holds one participant
per editor and block, so of two replicas an editor opens on one block, frames go
only to the latest; when it ends while an earlier one remains, the store drops what
it queued for it and starts the earlier afresh with a snapshot
(`BlockStore::replica_resumed`; be-host sends the replica a resend on its behalf,
and relinks it first if it holds another content type). The store hears a replica
end (`replica_ended`) once no replica holds the block. The two live replicas share
that one participant, so an editor edits through its latest replica: the dispatcher
refuses a `send` through an earlier one (`Denied`), and be-host relays a resumed
replica nothing but a snapshot until one reaches it. An earlier replica of a
content type the host does not link resumes with no link. be-sdk holds one replica
per block, and opens the new one before dropping the old when the content type
changes, so the new one is the latest. The shows watch is a queue the store hands over (`take_shows`).
Whether the account's access lets a call change what it names is the dispatcher's to judge, the
same for both stores (`may`: undo, redo, metadata, a parent, version control, a new block's place
and content), by what the store says of a block (`may_edit`, `may_place_in`, `lists`). The rest of
the host's policy stays in its store: `admit` translates a call's ids through the checkout's scope
and refuses what a preview or a host component may not do, and each method refuses what else its
host does and does the call.

Full-text search is a query of its own, not a `BlockQuery`: a `blocks.search` watch
(text and an optional `within` block) answers hits of block, document key,
snippet and match ranges, again whenever an index it read changes
(`editor.search(search)`; projects/be3/guides/blocks/host.md, "Search").

A `BlockInfo` carries type, author, parent (`BlockParent`), name, references,
access, artifact source, `locked` (viewable but no key yet, so metadata is
empty), `deleted`, and `unread`, how many things in it the account has not read for
a type that counts them (projects/be3/guides/blocks/host.md, "Unread counts"), which a row
shows as a badge (`CountBadge`).
What a block takes on the server is no part of it, as an edit in a block changes its size and
that of everything above it: the `sizes` subject of the same query says it (`BlockSize`: `own`,
the block alone, and `tree`, with everything below it; zero where the reader only knows it
exists), so a listing hears nothing of a key typed below it. `editor.block_size(query, id)`
follows one block's for as long as it is held or read, and tells of that one alone: read it only while something shows or sorts
by size, as the files do for a container sorted by size, their Inspect dialog while it is open and
the Storage page do. A size comes from there, never from walking the children. A list sorted by
size keeps its order while the pointer is over it, and takes its new one once the pointer leaves.
`out_of_reach` says the host is offline and holds no version of the block's
content whole (`Peer::held_head`), so it can be neither opened nor changed, nor have a block
added to it, until the host reconnects; the block picker refuses to make a
block there. `BlockInfo::reach` (`Open`, `Locked`, `NoAccess`),
`BlockInfo::label` and `be_sdk_beui::label_glyph` give every place that draws
a referenced block one way to show these states.

**Deleted blocks.** `deleted` is set when the mirror's walk up the parent
chain meets a link that does not hold (`Graph::deleted_root`; where it cannot
read a parent's references, not read yet or locked, it takes `BlockSummary::held`, and a chain into an
invisible block counts as live). Links to it still resolve; places that list
references mute it or list it last, and pickers never offer it.
`Editor::restore_block` (`block-command::restore`) lists it in its parent
again, or for a detached block puts it back where `DELETED_FROM` metadata says
(recorded by `be_host_stack::set_parent`), else into the account's Unfiled.

**Acting on a block.** Everything an app asks the host to do with an existing
block is one call, `blocks.act(block, block-command)`: undo and redo, history,
artifact, unlink, delete, move, reorder, place, restore, version control
(`version`, for the editor's own block), `share`, `leave`, `close-editor`,
`set-parent` and `define`. be-host-blocks' `Serving` matches on the
command: it checks and does `version`, `set-parent` and `define` itself and
hands the rest to be-host (`EditorAction::Command`). `move` takes a block out of
one container's content and into another's through their editors, and sets its
parent unless it moves a link; `set-parent` only sets the graph parent of a
block the app already holds in content of its own, so the two stay apart.

**Making a block.** `create-block(block, block-type, parent, defined, content,
owner-only)` makes one with the id the app picked, so it can use the block
before the host has seen it. Its `content`, like `write-content`'s, is
`be_lib_parts::WrittenContent`, the bytes of its new parts and its shape in
pre-order (`BlockContent::written`, whole as one part unless it reuses a
part), so a part the app holds by its ref alone, such as a dropped file the host stored (`Blob::stored`), travels as
that ref and is resealed under the new block's key as the host writes it. An
open block's replica takes a replacement whole, so the host refuses a
`write-content` that reuses a part while the block is open; be-sdk sends it, `set-parent` and `define` in the
order the app made them (`GraphCommand`). The host takes them only when the
account may edit the block and the parent. `owner-only` makes a block only the
account reads (projects/be3/guides/settings.md, Owner only).

## Presence

Presence is what a peer shows while it is there (a cursor, a selection), never
saved. `SessionMessage::Presence { kind, value }` carries one kind, sealed like
every session message. A replica sends a value only when it changed, keys
others' by `ClientId` and kind, and on hearing of a new participant shows it
what it is showing followed by `SessionMessage::Shown`, as a replica opening does to each
participant already there, so a late joiner sees everyone at once and each side can tell a
peer that shows nothing from one whose presence is late. `Shown` means everything shown as
of then; later changes come as `Presence` broadcasts. A replica opens showing what the
device showed (`opening.shown`, which the host keeps from its editors' `ShowPresence`, and
which `Replicas::show_on_opening` sets for a block not open yet), so its first `Shown`, and
each one a reopened replica sends, already holds it. A block open in two editors of a device
shows one value of a kind: the last said of those still shown, until none of them shows one
or is attached (`be-block-type-host`'s `Shown`). Editors get
`ToEditor::Presence { peers, heard }`, `heard` listing the peers whose `Shown` arrived
(`EditorMirror::heard`), and send `FromEditor::ShowPresence`; `editor.peers`
joins the replica as showing something does,
so an editor that never reads its content still hears its peers. On the app side: `editor.show(Some(&value))` and
`editor.peers::<P>()` over a `PresenceKind` (`be_block_content::presence`). The
framework shows a `UserActive` while someone looks at the block: its editor has a frame (it is a
tab, or entered in another block) and is in no tab behind another.

Each participant has a seat (`Participant::seat`), the lowest that was free as it joined, which
every device derives alike from the membership entries. `EditorExt::people::<P>()` gives who else
looks at the block, in the colour of their seat, and what they show of kind `P`; `PeopleBar` is
the dock's bar of them. A position in a text that a peer shows may be in what this device has not
heard yet: `Core::position_index` then answers none, and nothing is drawn of it until it has.

## Peer messages

`SessionMessage::Channel { channel, payload }` goes to one participant or all,
sealed with the block's key. A participant hears each sender's messages in
order and never its own; nothing is kept, so one not in the session never
hears it. Apps send with `editor.send_to_peers(to, &message)` over a `ChannelKind`;
`to` is a client id from presence. No app hears them: what does is a replica outside the apps,
such as a terminal's host. The terminal is built on it
(projects/be3/guides/terminal.md).

## Editors with their own model

The text editor needs a `Document` that hands out positions, so a cursor stays
on its character while others type: `be_sdk_text::live_text::LiveText` is that
for any `Text` or `RichText` field (a `TextField`, or `FieldOf::rich`/`plain`).
It keeps its own copy of the sequence and marks and turns local edits into
`Change::Text` and `Change::Mark`. `LiveText::sync`, called on every change of
the document and the projection, sends them (and a `break_step` wherever the
editor ends an undo group, `finish_history_group`), asks the host to undo or redo,
and applies others' edits in place. The projection must `record()` while a
`LiveText` reads its log (`stop_recording()` after), and only one `LiveText`
per projection syncs at a time: the canvas syncs the text being edited and has
the others take in their whole field. Carets travel as presence through
`be_sdk_text::SharedCaret` (`remote_carets` turns peers' into a `TextArea`'s
`remote_cursors`).
