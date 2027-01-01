# The client: peer, connection and live sessions

Part of the block stack (projects/be3/guides/the_new_block_stack.md). `be-block-client` is
a peer: a local object store, a connection, a refs database and a key book.
The host builds one per workspace (projects/be3/guides/blocks/host.md); `be` uses the same
crate.

## Connection

`Connection` is a `be_wasm_ops::net::Peer` (`Side::Guest`) that implements
`Caller`, so `be_block_protocol::read`, `ask` and `write` and the generated
`be_block_protocol::server::client` functions take `&connection`. It works in
no organization of its own: each call names one (a `Peer` its own,
`Peer::organization`), or none for the account's own, so one connection may
serve any of the account's organizations. Below it, `transport/` has a `Writer`, a `Reader` and a
`spawn` per platform (tokio and tokio-tungstenite natively, the browser's
`WebSocket` in `web.rs`, and in a guest the `net` and `timers` capabilities its spawner granted it
in `guest.rs`, projects/be3/guides/apps/runtime.md: its host answers them natively with be-lib-net's `Native`, this
crate's own native transport). A guest's `Reader` takes the socket's messages in a task of its own,
since the connection drops a `next` it stops waiting for and a message the host answered it with
would go with it; a guest speaks only websockets. Natively an `http(s)://` URL takes the server's HTTP
posts (`transport/native/http.rs`), one connection carrying frames a post at a time and another
the empty post the server holds while there are none, and both kinds go through `HTTPS_PROXY`;
`be_block_client::authorize` adds a `Be3-Gateway-Authorization` header for an
origin (natively and in a guest: a browser cannot add one to a websocket).
`be_block_client::call_once` makes one call that needs no sign-in as a one-shot
post (`post_once`: natively the HTTP transport, on the web a `fetch` with
credentials), which is how a browser sign-in is begun and polled. Every
connection signs in with its greeting: `Connection::connect` takes
`Credentials` (a token, or `Header` for the request's Authorization header a
proxy injects) and answers the connection and who it signed in as, or the
server's refusal, the connection then closed (projects/be3/guides/blocks/server.md,
"Signing in").

It opens the server's one `events` stream on the first `subscribe()` and pumps
it into one `broadcast` of `be_block_client::Event`. As it attaches, a peer
follows what it hears as it changes (`Peer::follow_topics`: a read with
`follow` of its keys, key work, roots and notification modes, and the account's
contacts, mailbox and storage, each let go of when the server refuses it, as it
does a block's agent); each topic arrives as an `Event` that says only to read
again (`KeysChanged`, `KeyWorkChanged`, `Roots`, `StorageChanged`, ...).
Blocks are read, not announced: `Peer::listing` reads a listing and the
sequence it was read at (`Listed`), `Peer::summary` one block (a `blocks`
query). What changes arrives as trees: `Peer::changed_since(entry,
since)` reads the tree of an entry point (`BlockSummary::entry`) from
a sequence, following it, and `Event::TreeAdvanced` tells when a
followed tree changed, once until it is read to its end
(projects/be3/guides/blocks/server.md, "Listings and following trees"); `Peer::unfollow`
stops. `Event::Roots` says the top, the trash or Shared with me may have
changed. A summary's `changed` orders it against every other of its block: the
refs database keeps the newest (`Refs::put`), and a change this device makes
offline is stamped just past the newest sequence it knows (`Refs::revise`). Key
work changing arrives as `Event::KeyWorkChanged`, on which the host reads it
(`Peer::key_work`) and tends it. A receiver that falls behind re-lists what it wants, reads again
the trees it follows and rejoins its sessions, as after a reconnect.

**Deciding the server is gone.** A socket can stay open with nothing behind it
(a laptop that slept, a proxy that stopped forwarding) and the transport never
says so, so `Connection` decides: see `CONNECT_TIMEOUT`, `PING_INTERVAL` and
`PONG_WAIT`. A server that answers pings but not a read is another matter: the
read fails by itself (`READ_WAIT`, `ClientError::Unanswered`), whoever asked,
once nothing has come for it or for what was sent before it for that long and
the server says that it has caught up (`Server::caught_up`, answered in turn
where a ping goes ahead, of any number of requests that wait: `INBOUND_BYTES`), so one it still works out, or whose answer is still
arriving over a slow line, is waited for. What changes something never fails
so, as asked again it might be done twice. `ClientError::is_unreachable` covers
a timed-out connect and a disconnect; a key lookup that could not reach the
server passes that error on rather than `Locked`, which means the keys answered
and none opens (projects/be3/guides/blocks/keys.md). The worker alternates
reading frames and writing commands and keeps reading while a write is under
way, so neither side's flood starves the other.

**Requests awaited.** `Connection::awaited_requests` names each request started through it
(as `Caller`) that has had no answer handed on, until the connection closes, as it does once it
decides the server is gone: be-host-stack reports them as busy reasons, so a driver's `settle`
waits for the server's answers but never on a link gone silent past that
(projects/be3/guides/running/drive.md, busy). Requests started while a `be_block_client::out_of_step` future
is polled are not counted: keeping in step (`Peer::drain`, and in be-host-stack reading listings,
revisions, trees and summaries again) is what `synced` waits for. A read is wrapped where it is
defined, by what it is, never by where it was spawned from. The `events` stream, pings and session sends go on the `net::Peer`
below and are not counted either.

Every deadline reads a `be_block_client::Clock` passed to
`Connection::connect`: `Clock::real()` except in tests, which pass
`Clock::manual()` and `advance` it. `Connection::due()` is the clock time the
connection next acts on silence; be-host's `Harness::miss_a_ping` advances to
each `due()` until it gives up. The fault relay (projects/be3/guides/blocks/server.md,
"Tests") supplies the silent server.

## Reading and writing

- `open` reads the block as this device has it newest (`Peer::current`: the
  head of its own commits still in the outbox, from its store, else the head
  commit and its objects in one `ReadContents`, with the session's journal),
  and decodes with `BlockContent::from_stored`; `read_contents` returns
  `Stored` (bytes and the parts they were saved in).
- `save` seals `BlockContent::parts` and publishes against the head it read,
  carrying the commit and the objects (nodes and chunks) that head lacks, so a
  save is one round trip and costs what changed. The outbox keeps a commit's
  full object and reference lists; `send_pending` sends them as changes from
  the expected head's (`held_by`, `references_of`). A merge, or new objects over
  half a frame, upload first (`push`): only what `MissingObjects` says is
  missing, through URLs (below).
- **Changing a block against its head** is `Peer::update(block, content_type,
  make)`, the one read-change-write loop: it reads the block (`current`), asks
  `make` for its new content (`NewContent`: the stored form and its references
  and derived metadata, as `NewContent::of` makes them for a `BlockContent`)
  or nothing, and writes that against the head read. A write refused because
  another landed first is read and made again, up to `UPDATE_ATTEMPTS`, then
  `ClientError::Contended`, so nothing it writes goes over a write `make` did
  not see. Before each write after a refusal it waits a step longer, with
  jitter (`backoff`), on the connection's clock when that is real; on a manual
  clock no real time passes, so it waits for nothing, and tests whose writes
  contend on purpose connect on one. The typed form reads the head's stored form alone, not
  the session's journal past it. `make` answers a future that borrows nothing of it, so an update is
  `Send` whenever that future is; state kept across reads (a type module, what
  was written) lives outside it. `update_content::<C>(block, ops)` is the typed
  form, for content this device decodes: `ops` answers the `LiveEdit`
  operations to apply to the content as read (the prefix registry, the
  account's block). `force_update` is the force form, for content that
  replaces the whole block (a block's bytes replaced): it
  writes the same content again over whatever head another write left. `reset`
  writes a blank over the head that does not open, and over no other. What that head holds and
  references cannot be read to tell a change from, so the commit is told whole
  (`NewCommit::whole`). Refused from the outbox, as another device wrote over that head first, it is
  let go of, and what was made on it set aside: no merge can be made without the head. No other write
  goes on a head whose nodes do not open: it fails. The CLI's
  edits, a sync pass listing a folder's children and the host's replacing a
  block's bytes all go through these.
- `read_contents` reads many heads at once, asking for up to `CONTENTS_BLOCKS`
  blocks per `ReadContents`, all sent together, so a tree costs one round trip,
  not three per block. The server decides how much of each comes back: the
  first blocks whose summaries fit its answer, and of their heads' objects and
  journals what fits beside them; `read_contents` asks again for the rest of a
  group, and fetches objects left out by URL. Export and `be download` use it.
- `load_first_part` loads a type's first part (`Loads::FirstPart`), fetching
  the content's own nodes (`Vault::missing_outline`) and the path to the first
  part's end, never the nodes the vault split a large part over, so opening a
  large blob costs the tree's depth; and
  `read_span` reads a byte range of a stored form, fetching only the objects
  under it: a blob's payload is read this way.
- `fetch` verifies hashes; `fetch_history` must run before asking history a
  question.

### Objects

Bulk object bytes never travel inside frames (projects/be3/guides/blocks/server.md,
"Objects over S3"). `fetch` and `try_fetch` ask `Query::DownloadUrls`, at most
`MAX_OBJECT_URLS` at a time, and GET each with `http::get`, at most
`MAX_OBJECT_BYTES` and `TRANSFERS` at once (`peer/transfers.rs`); an object
with no URL, or one the store answers 404 for, is missing, and bytes that do
not hash to what was asked are `ClientError::Tampered`. `is_part_of` asks
`Query::DownloadUrls` with a `holder`, so finding whether a part this device lacks
is one block's fetches nothing of another block's. `push` and imports ask
`Op::ReserveUploads` with each object's length and PUT the bytes of each one it answers a
URL for (none for one the server holds already) with the headers given; an
object the device does not hold (a part reused by its ref) is asked for with no
length, which the server answers none for or refuses as not found, which is
`ClientError::MissingObject`. Uploads go natively and from the web build alike (`crate::http`: in the browser a
`fetch` without credentials). An import uploads a batch's objects before
sending its creates and publishes, since those are sent as soon as they are
made. A transfer that may succeed later (`http::Error::Failed`: unreachable,
5xx) is `ClientError::Disconnected`, which callers retry or keep for later;
any other refusal is `Refused(Storage, ..)`.

### Unnamed parts

A part a part writer seals (`Vault::part_writer`, `Peer::part_writer`) is in the
vault before anything names it, and stays when nothing comes to: a compaction
let go of, a module's writer dropped before `finish`, a part no operation came
to name. The vault keeps track of these and a collection removes them.

- **Pins.** Each object a part writer seals is pinned (`Pins`) under the vault's
  lock before the writer looks for it in the store (the lock is not held across
  the store), by the writer while it is
  open and then by the `Written` its `finish` answers, until that is dropped. A
  `Written` borrows nothing, so a holder keeps it until the part is named:
  be-host-stack's `Saving` until the compaction's commit is in the outbox (in
  `write_at` and `compact_past` alike), and a module's replica, in its reach
  (`Reach::hand_written`), until a commit reusing the part is sealed here (one of
  its publishes, or `merge_diverged`'s merge: `Reach::named`) or the replica
  goes. Until then only the module's edits name it. A merge written elsewhere (a
  version-control merge's `write_content`) releases nothing: the pin stays until
  the replica goes.
- **Noting.** An object the store lacked when its writer sealed it is noted, with
  its block and its owner, before it is put. Only noted objects are ever
  removed; one the store held already was put by something else, which names
  it. A noted object put any other way through the vault (a write's own parts, a
  value, a fetch) or looked for by its presence walks (`holds_all`,
  `missing_objects`) is claimed: no longer noted, since whoever put or looked for
  it may name it now. While it is pinned, its owner's lookup leaves it noted (its
  own writer reads it back as it works, a merge reading what it merged); every
  other claim forgets at once, in the ledger too, so a crash before the pins go
  cannot leave noted an object another scope's kept commit names. A ledger that
  fails to forget fails the access that claimed. A writer looks for an object
  without the lock, notes it in the shared notes, and looks again, forgetting it
  if another owner put it in between; only then, under the lock and while its
  note stands, does it note it in the ledger (`Vault::note`). So a crash between
  the looks leaves the object noted nowhere, never collected, and a ledger row is
  never one owner's while another's commit names its object: any other owner
  reaching it once it is noted claims it, in the ledger too. The ledger keeps an
  object's first note; a writer that finds there another owner's note the shared
  notes do not hold forgets it rather than take it over. A claim forgets for
  good, which is a deliberate leak: an object forgotten after a lookup saw it,
  or claimed by a put whose commit was later withdrawn, is never collected.
- **Scopes.** Every scope's peer on a device has its own refs but shares the one
  object store (`be-objects`), so what one scope's writer let go of another's
  commits may name: sealing is convergent under a block's key, and two accounts
  that both edit a block seal its chunks alike. The vaults over one store share
  one `Unnamed` (`RefsDb::unnamed`, by the store's `ObjectStore::identity`, a
  `Ledger` in the refs under `RefsDb::DEVICE` whose rows are keyed by object and
  store), each as its scope's owner (`Scope::owner`), so pins and claims hold
  across them all. A peer over a store of its own (a push's `MemoryStore`)
  shares nothing with the device's. Peers over one store share an `Unnamed`
  only through one `RefsDb`: two databases over the same store would each let
  their own collections remove what the other's scopes reached. A store with no
  identity is never collected. The `Unnamed` is cached only while a vault
  or pin holds it, and read from the ledger again after. A collection looks only at its own owner's
  notes. Every access through another vault's store (`VaultStore`: a put, a
  presence check, a read, its part writer sealing the same object) claims what
  it reaches of another owner's, as a put does; and each access counts as under
  way while it runs, so no collection removes what it found before it claims.
- **Edits.** Between a part's `Written` going and a commit naming it, an edit
  may be all that names it: kept on the device (`OpenEdits`), set aside, or in
  the block's journal past its base, all opaque to the peer. A block that keeps
  any (`Refs::keeps_edits`) is left out of a collection, its objects still
  noted: after a crash or offline, the edit replays and seals a commit reusing
  the part, which the server, never having journaled the edit, may no longer
  hold.
- **Collecting.** `Peer::collect_unnamed` runs `Vault::collect` without
  awaiting. Its candidates are its owner's
  noted objects no pin holds, by block, less the blocks that keep edits and those
  the caller names as possibly sealing. Sealing is convergent only under one
  key, and a key is one block's, so only that block's objects can share a
  candidate's: a candidate is kept when an outbox or unsent entry lists it (a
  publish's objects and journal seal, a hold's objects), its block's journal
  base names it, or it is under a commit of its block this device holds, walked
  from the block's heads (its own, the server's, its summary's, the one read
  whole) and pending commits through their parents as far as they are held
  (`Vault::mark`), a generation at a time, stopping once every candidate is
  found, usually in the newest commits. The walk runs without the lock, so other
  scopes' reads go on; its own reads claim nothing. Then,
  under the lock, a candidate claimed or pinned meanwhile is passed over, and the
  rest are removed unless an access is under way; those found are forgotten,
  held from then on as any commit's objects are.
  Naming can cross blocks (a repository's snapshot trees name its members'
  manifests), and the walk follows only the candidate's block. That is safe only
  because a commit of the block itself names the object first, and the first
  collection after that commit forgets it, so no later one looks at it again.
- **Racing.** A writer pins before it checks the store, so a collection never
  removes what an open writer or a held `Written` names, and none removes
  anything while any vault's store access is under way (`VaultStore` counts
  them all, its own scope's too), since another scope's may have found an
  object it has not yet claimed. What it cannot see is its
  own scope's operation that has put or found an object and not yet recorded
  what names it (a seal awaiting its key, a fetch before `read_whole`): a host
  runs it only while quiet (be-host-stack's search loop, projects/be3/guides/blocks/host.md,
  "Compaction": no command or import under way), passing over each open block
  that owes a seal (`Owing`), whose seal may be under way.

A reference count kept per object would need every commit, outbox entry and
fetch to count what it names; a sweep of the whole vault would need the roots of
every kind of object it holds (logs, keys, version-control holds) and a listing
of the store. Noting only what part writers seal fresh keeps the collection to
those objects and their blocks' commits.

## Live sessions

A block being edited is in a session, which each device holds in its type
module's replica (projects/be3/guides/type_modules.md); the peer only relays, submits, seals
and stores for it. `Peer::relay` puts a relay on the connection without waiting
for the answer to the one before, so a pen stroke's presence costs no more round
trips than one message. A relay's sealed bytes start with a tag that tells the
module's messages from the stack's own (`peer/forks.rs`, `Peer::unseal` answers
`Relayed`): the one the stack sends is the head of the block's signed log a
device kept (`Peer::tell_log_head`), which be-block-type-host's replicas send
as they join the session and to each participant that joins after, and compare
as they hear one (`Peer::compare_log_head`; "Signed logs").

The server orders the session (projects/be3/decisions/live_edits_are_ordered_by_the_server.md).
`Connection::join_session(organization, block, tag)` (a `session` read that
follows) names the formats of the block's type the connection speaks
(projects/be3/guides/type_modules.md, "Peers"), and answers
the session's membership as of joining (`SessionState`), which
`Event::Membership` entries then follow; the session's events that arrive
before the join is answered are held until it is, so none reaches a subscriber
ahead of it
(projects/be3/guides/blocks/server.md, "Membership"). Of joins of one block on their way at
once (a rejoin asked while the first join is still out), the server answers
the newest last: it takes over what the others held, and only its answer
changes what the connection knows of the session and lets the held events go;
an earlier one answered after it changes nothing. Dropping a join's future
takes it off, so an earlier join still out answers in its place, and once none
is left what was held is told as it came. The session speaks its first
participant's tag (`Membership::tag`) and the server refuses submissions from
any other.
`Peer::submit` seals a submission's payload with the block's key and hands it to
the server (an `ordered` send), which numbers it, keeps it in the block's journal and
sends it to every participant, its author too, as `Event::Sequenced`; the answer
comes once it is kept. Every replica applies that one order. A replica keeps
`confirmed` (the order applied) and `visible` (confirmed plus its own edits not
yet numbered). The lease holder seals at pauses (projects/be3/guides/type_modules.md, Peers):
a seal is a publish whose `Write::seals_journal` carries the journal's base, which
trims the server's journal only as the commit wins the head, and every
participant hears which commit holds which sequence number (`Event::Sealed`).
A replica that follows takes the seal as its head by id, and its host fetches the
commit and its content at once (`Peer::try_hold`): the server prunes it once a
later publish replaces it, and what the follower seals offline on it needs it,
to seal and as the base its merge is made against. One fetch runs per block, and
the latest seal heard meanwhile waits for it (`Replicas::fetch_seal`); this
device's own seals are not fetched. A type that loads only its first part
(`Loads::FirstPart`) fetches the commit alone, whose content may be far larger
than what it reads. A merge whose base the server pruned before it was read starts
from what that seal sealed, replayed on the commit it goes on from, and where nothing
says what it held, what waits is set aside (`Peer::at_hand`, `Aside::Uncombined`). A
fetch that fails is not tried again; `Peer::reconcile` fetches the base itself once the
device is back online. A seal made offline on a head heard of and never read goes on
the commit this device's journal does (`held_under`), and once it read a merge it heard
of, its journal follows that (`Peer::follow_journal`).

- **One edit in flight.** A replica's typing waits in its `unsent` queue while an
  edit of its own is unconfirmed, folded by `LiveEdit::absorb_operation`
  (`SeqOp::absorb` for a sequence), stopping before the submission size limit
  (projects/be3/decisions/a_replica_keeps_one_edit_in_flight.md).
- **The lease** only decides who seals and who merges a head moved from
  elsewhere; taking it moves no state, since every replica has the order and the
  last seal's head. Every replica derives the holder from the session's
  membership (`Membership::holder`), and a claim (`Connection::claim`, a host's
  `Event::Claim`) takes it at once (a terminal host takes the block from the
  viewer that opened it).
- **Conflicts.** A merge over entries no seal holds, conflicting or not, first
  stashes the holder's side
  as a commit (`Command::Stash`, `Peer::stash`, held for the block until a commit
  takes them or the upload grace passes; offline the hold waits in the outbox, which names its objects for
  `collect_unnamed` meanwhile), so the merge has both sides as parents. The stash is marked with what
  it holds of the order, as a seal is ("The journal", below). A merge that conflicts
  reports a `be_block_type_host::Conflict`; be-host keeps it per block
  (`be_host_stack::conflicts`) and shows "See both versions".
- **Incompatible entries.** An entry this build cannot decode marks the session
  incompatible; every replica of the build passes over it alike, so their copies
  agree. An operation it does not know, which a newer build made, also leaves the
  replica diverged: it refuses to edit or seal, so the journal keeps the operation
  for a build that knows it, and the block opens again once such a build sealed
  it. A replica whose build is not the session's is diverged the same way.
- **Offline**, there is no server to order: the device numbers submissions in its
  own order over its own journal (`Refs::number_offline`, which numbers an OpId
  once, as the server does), and the replica, which
  holds the made-up session's lease, seals what it orders into commits the outbox
  keeps. Before it rejoins, the host seals it, so the work reaches the session as
  a commit that merges, not as operations.

## The journal

What the order numbered since the last seal is durable in the block's journal, so a commit can wait
for a pause. A journal is a base (a commit, or none for no content; the last sequence number it
holds; the session state as of it, sealed with the block key) and entries (sequence number, the
submission's id and base, its floor, when the server took it, and the sealed payload); the server
keeps it beside history, never in it (`be_server::journal`), and records its tag, a hash of the
formats it is written in (projects/be3/guides/type_modules.md, "Formats"). A journal starts on the
block's head when the first submission arrives.

- The server numbers and keeps each submission in one transaction
  (`journal::submit`, with `be_block_session::Sequencer`), refusing one of another
  tag while the journal holds entries or session state; a submission whose id the journal holds
  is answered and not numbered again.
- **Runs.** A `Run` is an order's name, which says whose entries its numbers count, and a
  number, which says how far along that order it is: a later run of one order holds everything
  the earlier ones numbered. It goes whole with everything that numbers entries: the journal
  (`Journal::run`), a seal of it, and the news of one. A block's order starts in `Run::first` of
  the server's database; one started over without what was numbered before (entries of other
  formats, or ones that no longer read) gets a name of its own, as every journal does when the
  server is restored from a backup, which numbers again what a device away may hold a seal of. So
  a seal made in another order is merged, never taken for held by its number.
- A seal trims it: the journal starts from the seal's commit at the sequence it holds, keeping what
  came after. The server's is trimmed by the seal's publish itself (`Write::seals_journal`, kept
  with the commit in the outbox (`InJournals::seal`, with its tag) so a drained seal trims too),
  only as it wins the head; `Peer::rebase_journal` trims this device's, and `Peer::trim_journal` the
  server's with no new commit (a publish of the head on itself, which the server takes only from the
  holder; none for a base with no commit, which stays on this device). A seal says its tag and its
  run of the order, and the server refuses one its journal cannot start from, whose holder merges
  the newest head or tries again (projects/be3/guides/blocks/server.md, "Membership"). One the
  server refuses for good, as it may do for the trim alone (a base naming an object the block
  lacks), goes again without its trim, sent at once or by a drain (`send_sealed`); a drain does so
  for one refused on the server's own head too (`send_waiting`), as nothing would make it anew.
  A merge is a seal too (projects/be3/decisions/a_merge_is_a_seal.md). A base that goes back while
  nothing after the journal's own base was numbered (the last one out, sequence zero) starts the
  order afresh. A trim that starts the order over under another name (`JournalSeal::run`) drops the
  entries it had, those of other formats or ones that no longer read, and the journal is marked
  `lost` until it moves to another commit, so every device opening the block meanwhile is told.
- This device's journal in the refs database copies what it heard
  (`Peer::heard_entry`), and is trimmed by
  this device's seals, so a replica opened offline opens on the order as this
  device last knew it; offline it also holds what the device numbered itself.
  Every join, first or again, makes it the journal joining answered
  (`Peer::keep_journal`, `replicas::mirror`): with no copy, the device would
  number offline from sequence zero, behind entries its replica opened on, and
  the replica would pass its own entries over as ones it applied (it reports
  an error when one of its pending submissions comes back so). It holds just
  what the replica was told (`Open::hear`): an entry that arrives while a join is on
  its way is parked (`Open::parked`), and kept only as the replica takes it past the
  join's journal (`hear_parked`), or neither has it if the connection drops first; past
  an entry that was lost, the replica joins again. A
  journal behind its replica also marks a seal of the server's entries as made
  offline, which leaves the server's journal untrimmed and its edits counted twice. A
  made-up session is opened in one place (`loads_made_up`), whether offline, before a slow
  join is answered or after a module restarts: on this device's journal, on the commit it
  starts from, or, when a seal of this device's order in the head's history holds all of
  it, on the head with the device's order started afresh there (`mirror_afresh`). A block whose
  journal holds entries this device numbered offline, their only copy, does
  not join on opening: it opens on that journal, seals, and joins once a drain
  sent the seal (`Replicas::created`), as a block made offline does. A seal made
  offline (`SealedThrough::offline`, whose run names the device's own order) is, on the
  server's journal, a head to merge, never a seal the journal reaches. A
  seal made in a made-up session that holds only entries the server numbered,
  every one past this device's journal's base on a base the server holds and numbered, or one that
  waits to be sent and counts that order itself (`server_numbered`, `Peer::base_numbered_here`), counts the server's order and is not marked so: a journal
  the server answers on that base reaches it, as a replica that sealed after a
  crash and joins finds, rather than merging it in on top of the entries it
  holds. Other devices' replicas take such a seal as their session's seal
  (`sealed_here`) rather than merging it. Such a seal carries its journal seal
  too, so the drain's publish trims the server's journal; and when the drain
  finds it diverged (another device wrote the block meanwhile), the merge that
  goes over it carries the journal seal of the newest waiting seal that has one
  in its place (`Write::trims_journal_to`, `Peer::waiting_journal_seal`, down
  the commits the waiting publishes go on), its base that seal: a parent of the
  merge, or one below seals made offline above it, which the merge holds and
  uploads with it (`Peer::brought_in`). Left untrimmed under a head that holds
  its entries, the journal would be replayed on its base and the head merged in
  on top, counting them twice (be-host-stack's
  `a_seal_made_as_the_connection_dropped_and_merged_with_a_rename_counts_its_edit_once`
  and `seals_made_offline_above_a_seal_the_drain_merged_count_each_edit_once`).
  So every seal of the server's order made on the journal's base trims it as it,
  or a merge over it, wins the head
  (`every_seal_of_the_order_made_on_the_journals_base_trims_it`).
- **A head past the journal's base.** A replica can open on a journal whose entries the head holds
  already: the seals wait in the outbox when it joins, or the crash came before this device's
  journal moved to a seal or a merge. Merged in from the journal's base, the head would count them
  twice. So the replica first settles at the newest seal in the head's history of the order it is
  in, from the commit it is on (`CommitStore::sealed_on`), if it holds one it can reach, and merges
  the head from there.
- **What a history holds of the order.** A seal of the server's order holds the commit it goes on
  from and the entries through its number, and nothing else. Two devices may start one order from
  different commits (a head written beside the session moved the block's), so a number alone does
  not say what a seal holds. Every commit records the most of the order its history holds and the
  commit that goes on from (`Commit::ordered`, filled in by `CommitStore::put`), so a head still
  says so once the server thinned the seals below it, one commit a minute kept. A merge starts from
  the nearest commit of one side that the other holds all of (`CommitStore::common_ancestor`): one
  in its history; a seal, when the other side holds as much of the order and what the seal goes on
  from; or a session's merge of commits it holds, which adds nothing to them. A seal that keeps a
  stash has two parents too, and holds the entries it sealed besides, and a repository's merge holds
  how someone resolved it: neither is held for its parents' sake. Two seals of one order made on
  different commits may leave no commit that holds just what both sides do: the merge then starts
  from the nearest commit both hold with the entries both count replayed on it by the type's module
  (`MergeBase::Replayed`, `Peer::shared_journal`, be-block-type-host's merge_base.rs;
  projects/be3/decisions/a_merge_base_replays_the_shared_entries.md). Entries trimmed from this
  device's journal stay with the newest commit that waits for that (`InJournals::numbered`); where
  they are gone or of other formats, what waits is set aside (`Aside::Uncombined`), and a replica
  with nothing waiting is told `Resume::Uncombined`. A commit may also hold edits the server was sent
  and never answered, which its order may hold too: it says which (`Commit::unanswered`), and those
  the other side counts are replayed on the base as well, or where a seal trimmed them, told by the
  server's journal (`Peer::server_journal`), so each counts once. A merge that brings in commits waiting to be kept in
  history (a restore made offline) is kept for them, with what they keep as its parents
  (`Peer::kept_by_waiting`), as the server is sent the merge alone. A cut history of the block's head
  also holds the commit the server last took from this device (`left_head`). A device numbers
  another order each time it leaves the server's, so each has a name (`Peer::own_order`), kept with
  this device's journal until the journal is the server's again, and a seal of one counts in that
  one only (`sealed_offline_on`; be-block-type-host's
  `a_seal_of_an_earlier_offline_order_holds_nothing_of_the_next`), and a seal of the server's order
  counts for a journal or a made-up session only through the entries the server numbered there: this
  device's own entry of a later number is another one. Before a merge, a holder stashes the server's
  order it holds past its last seal by itself, marked as a seal is (`stash_ordered`), and asks how
  the head relates to that. (be-block-commit's
  `a_merge_starts_from_the_most_of_the_order_both_sides_hold`,
  `a_seal_that_keeps_a_stash_is_held_only_as_far_as_its_order_is` and
  `seals_of_one_number_on_different_commits_hold_different_content`, be-host-stack's
  `a_block_opened_before_the_outbox_drained_counts_each_edit_once`.)
- **A journal that does not open.** This device's journal may hold edits nothing else does, so
  one it cannot open (its key is not here) is left as it is: the block waits for its key as any
  locked one does. A server's journal that does not open once the block's keys were fetched fails
  the join alike. What this device heard and failed to write stays in memory and is written with
  the journal's next change, in one transaction (`Refs::write_journal`), so the database never
  holds an entry past one it lacks. An entry it numbers itself and fails to write is not numbered.
- **A seal on its way.** The holder goes on applying the order while its seal
  waits on the server. The seal's commit records the last sequence it holds
  (`Commit::sealed_through`), and the server trims the journal to it as the
  commit lands. A seal that has not landed yet leaves the journal on the commit
  the seal was made on: a replica opening on the
  seal replays the journal there and takes the seal as its head when the journal
  reaches the seal's last entry (`journal_for`), and is answered as
  the replica's news (`Resume::Sealed`) only when the seal counts the same run
  as the journal (`SealedThrough::run`): a seal of another run of the
  order is merged as a head.
- **Which edits the order holds.** The journal's base names, per origin, the last
  counter the order numbered (`wire::BaseState`), and a device keeps one origin per
  block (`refs::OpenEdits`), so edits it gives again after the trim that dropped
  their entries are found there and not numbered twice. The base names only the
  `BaseState::KEPT_ORIGINS` origins numbered most recently: an accepted limit. A
  replica opening on a full base that no longer names its origin cannot tell
  which of the edits it submitted the order holds, so it sends none of them
  again (those up to `opening.kept-submitted`) and tells each editor it may have
  been sent (`UNCERTAIN_EDIT`); edits it never submitted are sent.
- Joining (`Connection::join_session`) answers the journal as of joining, and
  what the order numbers after reaches the connection as `Event::Sequenced`, so a
  replica opening on the journal's base needs nothing from another client.
  `read_contents` answers each block's journal (`BlockRead::journal`, opened;
  offline the device's); a reader applies it with `Modules::readable`, which
  replays it through the type when its tag is the type's and its base is the
  head, and reads the head alone otherwise. Export, `be download` and the
  tracker's reads go through it; `be sync` reads heads alone, since it records
  which head it synced and what it writes to disk must be that head.
- A replica of other formats opens on the head alone, following the order from
  its last number, and reports the edits lost (projects/be3/guides/blocks/host.md, Undo); its
  holder starts the journal over.

## Signed logs

A block's signed log (projects/be3/guides/blocks/server.md, "Signed logs"; `peer/log.rs`)
is read and appended a page at a time, and nothing the server serves of it is
taken unproven.

- **Appending.** `Peer::append(block, app, payload)` seals a random
  32-byte salt and the payload under the block's key, signs the entry's id
  and the hash of the app's id, the salt and its bytes (`Statement::LogEntry` over `Said::hash`,
  so the signature binds the organization, the block and the app, verifies wherever the
  plaintext and salt go, and confirms no guessed payload to whoever lacks the
  key), and keeps it in the outbox (`refs::Op::Append`). Offline with no key of
  the block here yet (one shared with this account before its join fetched its
  keys), it keeps the entry as written (`refs::Op::Unsealed`, shown in
  `kept_entries`) and answers `Appended::Kept`; the drain seals it in its place
  right before sending (`seal_waiting`), and while the key cannot be had it and
  the entries after it wait, never sent unsealed. Where the key it has is outdated and the log
  stays short of what gives a new one, they are given back after `peer::WITHHELD_DRAINS` drains
  in a run, as refused ones are, below (`refuse_unsealed`), which the stack tells of while the
  block is closed. One sealed under a key outdated
  since is sealed again under the key there is then, its announcement too, or
  waits the same way (`unsealed_outdated`); from an account that may append no more, it
  is refused on the device. Opening strips the
  salt (`LoggedEntry::opened`, a `Said`; `LoggedEntry::bytes`); a payload that
  opens to less than a salt is `LoggedEntry::malformed`. The leaf
  commits to the sealed bytes, so after a redaction who wrote an entry is the
  log's word, its signature no longer checkable. Online, with nothing of the block waiting ahead of it,
  it goes at once with any of the block's entries that wait
  (`send_appends`, batched), answering `Appended::Logged` with its place and
  arrival; otherwise `Appended::Kept`, and the drain sends it in order
  (`Drained::Appended`). A log's entries wait only behind the block's
  creation, never behind its content: a diverged publish holds none back. One
  the server refuses for good (`Peer::never_taken`, or access lost) leaves the outbox
  (`Drained::NotAppended`, `Appended::Refused`) and is kept, with why, until the app lets it go
  (`refused_entries`, `let_go_refused`; `Table::NotAppended`), so what the app
  shows of it outlives the editor and the device starting again. A local
  account numbers and stamps entries on the device (`append_locally`),
  keeping its tree's right edge (`KeptLogHead::frontier`).
- **Reading.** `Peer::read_log(block, from, limit)` reads a page and follows
  the log. The page is taken only when its range proof ties its entries to the
  head the server names (`merkle::range_root`), every payload matches its
  hash, and a consistency proof shows that head extends the one this device
  kept (`merkle::consistent`); then the head and the page are kept in the refs
  database (`Refs::keep_entries`; `KeptLogHead`, and entries by block and
  place), and opened, the block's keys asked for once if one is missing. A
  page anywhere in a log, the first of a million-entry chat's or one a search
  hit points into, costs that page and O(log n) hashes (`LogRead::proof_hashes`).
  Offline it answers what was kept, from `from` up to the first entry it
  lacks, and fails for a log this device never read. `Peer::kept_log_tail` is
  the newest entries as kept, without asking the server; the head may be past
  them. `Peer::logged` takes an `Event::Appended`: at once when it extends
  the kept head, else by reading from the kept head. One told late, after a
  read moved the kept head past it (a page from the log's start, an export),
  is answered all the same, as proved against the kept head, never the head
  the push names alone: those it holds as held, the rest read again
  (`read_log`). Whoever follows the log drops those it holds by their place.
  `Peer::redacted` takes an `Event::Redacted`: the kept entry loses its
  payload (its leaf stays, so the log still proves it) and comes back as it
  is now.
- **Cut and forked logs.** A head the server serves that does not extend the
  kept one (shorter, or with other entries) is `ClientError::LogForked`, and
  nothing of that answer is kept; so is a push of a head no longer than the
  kept one that differs from what is held. A page that names an id twice, or
  whose arrivals go back (within it or against the entries kept beside it), is
  `Tampered`. The kept head moves only by compare-and-set
  (`Refs::keep_entries`): a page checked against a head that a push or another
  read moved meanwhile is read again against the head kept now, so a head is
  never replaced by an older one or a sibling; one that moved to the page's
  own head takes the page as it is. A push told late is checked against its
  own proof first: one that does not prove is `Tampered`, not a fork. `forget` drops a log's entries
  but keeps its head.
- **Comparing heads across devices** (`peer/forks.rs`; projects/be3/guides/blocks/keys.md,
  "Forks"). A server can show two devices two logs, each consistent with itself;
  only comparing their heads catches it. A device hands out the head it kept
  signed with its account's key (`signed_log_head`,
  `Statement::LogHead`; the account's devices share the key, so it
  names the account, not the device). `Peer::compare_log_head(block, theirs,
  via)` takes nothing on the server's word: `theirs` must verify under the key
  this device holds as current for its account (its own, or a contact's newest
  verified key no broken chain superseded), else `Forged`; an empty head with a
  root is `Tampered`, and the empty head agrees with every log, asking nothing,
  so the server can plant no fork. It
  then reads the log's head as served now (proved against the kept one), and
  takes a head of the same size only if it is that head, a shorter one only if
  the root the server proves its log had at that size (`LogPage::known_root`,
  with `known`) is theirs, and no longer one. That last assumes one linearizable
  server per log, which only grows: this device read after the other kept its
  head. A pair that does not prove is a fork (`LogAgreement::Forked`, the
  server's root at their size and its proof kept as evidence, `LogFork::prefix`
  and `proof`); so is a head the server serves this device shorter than the
  kept one, or than one it named meanwhile, or of its size with another root
  (`ClientError::LogForked`, `HeadFrom::Server`). A proof that does not check,
  in a comparison or a read against the kept head, is `Tampered`, kept as a
  verdict of its own (`ForkKind::Misbehaved`), so one place answers whether a
  block's log can be trusted. The first
  per block is kept in the refs database (`LogFork`, `Peer::log_fork`), written
  before it is held, and stays for good, unless it holds nothing and a later one
  holds (`Refs::found_fork`). One only the server could cause (`LogFork::holds`:
  not a fork against another account's head, which that account could make up)
  holds the block's log (`Peer::log_held`), as if the server were unreachable
  for it: appends wait in the outbox unsent (`Appended::Kept`; a drain skips
  them, and `PendingCounts::held` counts them apart from what waits), a read
  answers what was kept, a push of the log or of a redaction is let go, sending
  a redaction is `Disconnected`, and a later comparison answers the kept
  verdict without asking. Nothing tells the person
  (projects/be3/decisions/a_forked_log_is_held_not_shown.md). Comparing needs the server;
  offline it answers `Disconnected`. Heads reach a device three ways: through the
  account's own block, where each device shares its heads, signed, and compares
  those its other devices shared (`Peer::trade_account_heads`, which
  be-host-stack's worker runs as the connection comes up, one pass at a time; at most
  `SHARED_HEADS` shared a pass, blocks holding none first, then those shared longest ago;
  a block's head moves forward only over one that agreed, and one no verified key signed,
  such as one signed before a phrase change, is replaced; `AccountBlock::log_heads`, by
  organization and block, keeps at most `KEPT_HEADS`; the account's block is the same
  server's, which can withhold it, hiding a fork, never planting one);
  in the block's live session (`Peer::tell_log_head`, "Live sessions"); and in
  commits: each seal
  names the head its device kept, signed (`Commit::log_through`, sealed with
  it, and sent as `NewCommit::log_through`), and `load_head` compares the one a
  commit names (`compare_commit_head`): only for a log this device reads, a
  head that is not its own, and each such head once a run; what goes wrong
  asking is let go, since it is no reason to refuse the commit.
- **Exports.** `Peer::export_log` reads a block's whole log, opened, as an
  export carries it (`ExportedEntry`, `transfer::SavedBlock::log`), each entry
  naming the block it was written in, and `Peer::verify_exported` checks an
  entry against that block and its salt, wherever the file was imported, with
  no key of the block. A redacted entry, or one this device cannot open, is
  carried without what it said, and verifies as nothing (`None`). Offline it
  carries the run from the log's start this device kept. An export proves
  each entry's author, app and block, not that the file holds the whole log
  or its order: it carries no head or proof, so whoever edits the file can
  drop entries or reorder them unseen.
- **Imports.** An import keeps a log's entries as read-only history
  (`transfer::renumber` keeps them; a duplicate starts an empty log): each
  goes in the new block's outbox behind its creation (`peer/import.rs`), its
  payload the entry as it was written (`ExportedEntry::sealed`, told apart
  from what an author says by its first byte), so it reads back as
  `LoggedEntry::imported` and still verifies against its own block. The
  importer signs each with its place in the new log and the history's length
  (`ExportedEntry::sealed`), and its verdict (`Peer::verify_imported`) is
  `Bad` unless it landed at that place, within that length, appended by the
  block's creator: no member can replay another block's signed entries into
  this one, and the entry alone decides it, with nothing read, the same on
  every device. An author neither this device nor the server knows a key of (an account kept on a
  device alone, one of another server) is `Unverified`. No verdict rests on the
  file's arrival (`verify_exported` passes none). New entries append after
  it. A file carries a block's history as its own leading run, each entry as
  written in the block it names (`Peer::export_log` exports an imported entry
  as its original), then the entries written in the block, so a chat imported
  and exported again keeps its history; `transfer::decode` refuses an entry
  written in another block after one written in the block it is saved with.
- **Redactions.** The server tells a log's followers of each redaction
  (`Event::Redacted`). `Peer::redacted` takes the server's word for it, as the
  server holds the payloads and may drop any anyway; the entry's leaf stays,
  so the log still proves the entry and who wrote it. The server numbers a
  log's redactions (`LogPage::redactions`), and each read names those since
  the count this device caught up with (`redactions_after`,
  `Refs::log_redactions`), told again as `Event::Redacted`; as it connects a
  device asks of every log it read at once (`catch_up_redactions`,
  `Query::LogRedactions`, a few hundred logs a read), so one
  pushed while it was away still reaches it.
- **Who wrote an entry.** `Peer::verify_entry(block, app, ..., said, signature)`
  is `verify_authored` over what the app said and its salt, with the entry's arrival,
  which only the server sets, so a contact's replaced key that
  signed an entry the server took after this device learned of the new key
  answers `Replaced` (projects/be3/guides/blocks/keys.md, "Verifying").

## The refs database

A `Peer` keeps what it learns in `RefsDb` (`be_block_client::refs`, SQLite on
every platform, in the origin private file system on the web), keyed by server,
account and organization: local and last-known remote heads, the newest head
whose content it has read whole, raw `BlockSummary`s (metadata stays sealed),
the pages of signed logs it read and each log's last verified head,
key rows and wraps, verified contacts, every contact's name and the escrow chain, the workspace list, the
outbox, the unsent area, each block's journal and the blocks the search indexer let
go (`Peer::let_go`). A sealed commit and its local
head are written in one transaction (`Refs::push_publish`), and so is a publish
settling: its outbox entries leave as the remote and local heads move on
(`Refs::settle`), so no reader sees an empty outbox beside the old heads. The
remote head never moves back to one it descends from (`Peer::behind`): the
server's head only moves on, so such a head was heard of late, from a summary
read before this device published and answered after, or from a merge settling
a divergence a later one already settled. A server restored from a backup, whose
head is older, is caught up by the next publish: rejected with the server's
real head, the device merges against it (`Peer::reconcile`) and the published
merge moves the remote head on. A record that no
longer decodes is skipped on load. Records are in
be-wasm-schema's format after a version byte.

`Peer::list(listing)` reads any `Listing` (`Peer::listing` with the sequence
it was read at; `children` is its only shorthand, and `summary` reads one
block): every page of a long one (`Listed::next`, in the order of
block ids, a `References` listing too), and the summaries
of each page's `rest` with `Query::Blocks`, `MAX_SUMMARIES_ASKED` at a time,
keeping each block once and leaving out a summary read later that the listing
would no longer hold (`still_in`). A block's references past
`MAX_REFERENCES` are refused before anything is sealed or put in the outbox
(`bounded`). The refs database keeps one summary per block, the larger `changed`
winning, and a listing is the ids it held: a copy kept per listing went stale offline (a listing fetched
before another device's seal, or the copy a parent's listing held). A listing
is kept as a row of its own (that it is known, and the sequence it was read
at) and a row per block it holds (`Table::ListingEntry`), in the order of block
ids as the server answers, so a listing read again, a block added offline or
one moved writes only the blocks that joined or left it, and a watcher of a
folder gaining children one at a time writes in proportion to them. The outbox is
indexed by block too (`Outbox::of`), so laying what waits over a listing's
summaries reads only each block's own operations, and a folder read again while
thousands of operations wait costs in proportion to the folder. Offline, a
listing answers as the summaries place its blocks now:

- a block's `References` are what the content it kept references
  (`Peer::references_here`), so a seal or an offline commit after the listing
  was fetched shows, or the listing as fetched when it kept none. So does a block whose
  creation waits in the outbox answer online, as the server cannot;
- its `Backrefs` are the listing as fetched;
- the `Deleted` blocks are those put nowhere and those their parent's content
  names no more (`Peer::deleted_here`, which answers a local account too); where
  that content is not here, as their summaries say (`refs::lies_in`);
- a block's `Children` are those the listing held
  that their summaries still put there, then those whose summaries put them
  there and changed after the sequence the server answered the listing at
  (`Refs::listed`, kept with the listing). So a block made online, moved in,
  or pushed since the listing was fetched shows, and one moved away does not.

A summary is dropped only with the blocks `forget` drops, so one the server no
longer lists stays until then. No summary names what its block references:
`Peer::content_references` reads it from the block's newest commit this device
has (one in the outbox first, else the summary's head), with its parts'
(`references_of`), or from its metadata for a block with no content yet, in
the content's order. A local account answers `References` and `Backrefs` from
it too, having no server that keeps references.

`Peer::cached` builds a peer from it with no network, and `Peer::attach` hands
it a signed-in connection later (after every reconnect), which opens the
organization and refreshes keys and contacts. While disconnected, `summary`,
listings and `read_contents` answer from the cache, and `open` reads the local
head first while it has unpublished commits. The peer goes
over to it (`is_attached`) only once that is done, however long the server takes:
what the device does meanwhile it does as offline, asking nothing over the new
connection, so a host attaches beside its loop (be-host-stack's `Line::Down`) and
what is typed is kept. A command only the server can answer waits until the
attach ended.

A summary's head is the server's newest: it names neither this device's own commit waiting in
the outbox nor one the server took since the summary was read, so whatever shows a block goes by
`Peer::head_of`. This device may never have read it either (another device moved it). Offline,
content is read at `Peer::held_head`: the first whose objects the store holds whole of this
device's own while it waits in the outbox, the server's, the last one this device wrote, and the
head last read whole (`Peer::read_whole`, which `read_contents` and a replica's whole load record).
A block with none has nothing to read offline.

A push notification (projects/be3/guides/blocks/server.md, "Notifications") opens with
`be_lib_web_push::open` (the device's own RFC 8291 keys; a browser does this
itself) to a `be_block_protocol::PushMessage`: organization, block, the sender
the server vouches for, then the text sealed under the block's data key with
the organization, block, sender and send time. `Peer::open_notification` opens
that offline from the cached key rows, with no block load and no type module,
refusing one sealed about another organization, block or sender, or older than
`MAX_NOTIFICATION_AGE_MILLISECONDS`; `Peer::contact_name` and `Peer::kept_name`
name its sender and block from the refs database alone, for a device that opens
a push with the app closed (`be_host_stack::device_push`).

Under a root the host's platform reaches the stack's instance for its pushes
through the root (be-sdk-root's `relay_push`): it asks (`host.push-asks`) the
server's key, to register or forget a browser's subscription, to keep a
distributor's address (Android; the instance makes this device's keys, keeps
them in its own directory and registers the endpoint), and to open a push
received, opened by the browser (`ReceivedPush::Opened`) or sealed to the
instance's keys (`Sealed`), and to open a pressed notification's block, each
answered as the instance answers (`host.answer-push`). The host knows no block:
the notification it shows carries `opens`, bytes the root chose (the
organization's id and the block's), which a press hands back
(`PushAskKind::Pressed`) and the root asks the instance to open (`open-pushed`:
its organization opened first, the block shown once the stack lists it, within
`PRESSED_PATIENCE`). The root tells the host when to register its browser
subscription again (`PushSync::Subscribe`, as the instance connects) or drop it
(`Unsubscribe`, once it keeps no account; `host.sync-push`, `relay_push_sync`). A distributor's address the instance
registers again itself each time its stack connects, since the server keeps an
endpoint per organization (be-host-core's `register_kept_push`).

## Saving and the outbox

A save is a `be_block_client::Write` in two steps: `Peer::seal` writes the
commit, records it in the outbox and moves the local head; `publish_sealed`
sends it. `Peer::write` does both.

- **Offline**, a failed publish stays in the outbox (`Peer::write` answers
  `Saved::Kept`), as do creates (`refs::Op::Create`), moves (`Op::Move`),
  defines on a block with no content (`Op::Define`), holds of objects for a
  block (`Op::Hold`, from `Peer::hold`, which version control puts on its
  snapshots) and entries for a block's signed log (`Op::Append`, "Signed
  logs"); creates, moves and defines rewrite the cached summary so listings show
  them, and later ones for a block queue behind earlier ones. `keep_creation`,
  `keep_definition` and `keep_move` put them there online too (the host's
  path); a publish waits behind a creation, move or define of its block, and
  behind a commit of it sealed earlier that it does not build on (a definition
  `keep_definition` sealed on the head it went on too): sent first, it would
  leave that commit behind, so the drain sends both in order and merges them
  (`Drained::Diverged`). A publish that waits answers `Saved::Kept`, never a
  head the server has. Every
  summary the server gives is laid over with what the outbox has yet to send of
  its block, a waiting move's parent and the metadata of a waiting define or of a
  waiting commit on the server's head as this device knows it, as it is
  kept (`Refs::set_listing_locked`, which `Peer::note` and listings keep it
  through) and where it is returned (`Peer::summary_with_outbox`), and a server
  listing with what the outbox adds or moves (`Peer::with_outbox`): an answer
  the server gave before those reached it would otherwise undo them here. A
  listing is laid over too with each block whose creation or move the server
  took while it was out (`Peer::sent_since`, marked before it is asked for), as
  this device now has it: calls on one connection are answered in order, so
  the answer was read before the server took that write. One the server
  refused was never taken, and the answer stands for its block.
  Each goes up as one write: a creation as `[create-block, put-keys(rows)]`
  (`Creation::ops`), a move as `[move, put-keys(rows)]` with the keys
  `Peer::rescope` made for its new scope (none within one), and a define as a
  `publish` with no commit, expecting no head. Sending a move carries its
  databases' prefixes along (`Moving::from`).
  `Peer::history` answers offline with the history the device holds, walked
  from the server's head as last heard (`history_held`): it can hold commits
  the server has since pruned, where online it lists only what the server keeps.
  It is newest first either way.
  Sharing, access, members, invites, agents, contacts and pairing need the
  server.
- **A local account** (`Peer::local`; projects/be3/guides/hosting.md, Local accounts and the default server) has no server:
  its refs scope has an empty server, and the session row is made on the device
  the first time (role editor, kind personal, no escrows). It runs every change
  through the offline paths above, then settles the outbox on the device as a
  server would answer it (`settle_locally`, which is its `drain`): creations,
  moves, definitions and holds are final as they are kept, and a publish is the
  block's head when it goes on the head the block has (`publish_locally`, the
  server's compare-and-swap), else `Saved::Rejected`, or `Drained::Diverged` to
  merge. A settled commit or hold grows the block's `size` by the bytes of the
  objects it did not hold yet, and the `tree_size` of it and every block above
  it, and a settled move carries its `tree_size` along (`Refs::grow`,
  `carry_tree`), as a server counts them. Listings answer from every summary it
  holds (`Refs::local_listing`),
  history from its store (`history_held`), and what needs a server is refused as
  offline. be-host-stack runs it when its `Config` says `local` (set outright,
  never read from an empty `server_url`): the line never goes up (`Line::Local`), the stack starts
  as arrived (`arrive_locally`), and its status says `local`, which the host
  shows as saved rather than offline.
- **Attaching a local account to an account on a server**
  (`be_block_type_host::attach`): `survey` compares the two, sending nothing, and
  answers the rows a person is shown, by what becomes of each file (`Arrives`),
  with the blocks and bytes counted by the walk that also makes the lists that are
  carried. It lists nothing when all is there, so a stop is gone on from by
  surveying again. `attach` surveys again itself, and refuses where that shows
  something else than the person saw, a file belongs to another account
  (`Query::Taken` tells of one this account may not know of) or there is no
  room. Else it puts all of it in the outbox in one write
  (`Peer::carry`; keys.md, "Carried between a device's accounts"). A block goes under its id
  into the place it has. My files and Unfiled are each account's own: what
  lies in them goes into the account's where those are empty or it came from
  there, else into a workspace made for it, whose id is worked out from the local
  account, so a second attach finds it. Only one that lies as it was made is gone on with: where the
  workspace is not at the top, or the folder for loose things not in it, or either is another's, the
  next id is taken, up to `PLACES` of them.
  Whose a block is that something goes onto or into is read from its signed logs
  (`Peer::signed_onto`), never from its summary, and so is who else reads it
  (`Peer::shared_at`), which its row tells whoever owns it (`Row::shared`). A My files or Unfiled
  that is another's by its log takes nothing.
  What a block brings is `Peer::brings`: its commits, what it holds for good
  (`Table::ForGood`: a repository's versions, which none of its commits names),
  its name where no commit holds that (the local account has it as new until the server took it:
  `Defining::from`), and its signed log as imported history, each
  entry under an id worked out from its own, so one sent twice is there once. A
  log's entries name each other by place, so one that went on on both sides has no
  order to be merged in. That, a block that doesn't read, with what lies in it, one
  the server says of what its signed logs don't, and edits no commit holds or that
  were set aside make a row of their own (`Arrives::Stays`, `Why`): the rest goes, and the
  local account is not empty until none is left.
  A file that both sides have, after a detach, brings its commits since the two parted, which the server's
  are merged with as after a long time offline. Where it lies (`attach/places.rs`): one moved or
  deleted on one side since is so on both, where both moved it it goes where it is here, and one
  deleted there and changed here comes back. Where it was at the detach is what the local
  account's own log says first, to which local moves add nothing. One that was moved or deleted
  there alone is told apart from the rows (`Apart`), as nothing is sent for it.
  Files that the server has under another account stop it (`Arrives::Another`). Where that account
  is signed in on this device too, it offers its own of them to this one (`Peer::hand_over`, which
  makes the two contacts first), the tops alone, and this one takes them over (`Peer::take_over`):
  accepts, moves each to the top of its own files, one in the trash back there after that, and takes
  the other's grant away. The move is sent at once and never kept for later, as until it lies
  elsewhere the other account reads it in the folder it was in. A stop after any of these is gone on
  from. They are on both sides then. The space they take counts against the other until the move,
  and what lies in them goes on counting among its number of blocks.
  Each new workspace's row says whether one there has its name already, and what goes into a
  workspace only the account reads says which (`Row::there`).
  Before anything is carried, the account's block keeps the local account (`Peer::keep_former`,
  `AccountBlock::former`): its name, the key it signed with and which workspaces came from it, and when.
  Every device of the account adopts them as it reads its contacts: what that key signed is
  `Verified`, by this account (`Peer::is_now`), so its chats say "You" and a workspace's details in the
  files where it came from (`account.came-from`). Anyone else knows no key of it, nor does the server,
  and reads what it wrote as `Unverified`.
- **Detaching an account from its server** (`be_block_type_host::detach`, `peer/gather.rs`): a new local
  account is given the account's files, the way attaching gives them, once all of them are on the device.
  `find` lists them from the server, never from what the device last heard: what lies under the tops this
  account owns by their signed logs, the trash too, and apart from it what stays there, by name (`Found::others`)
  or, where others keep a file in its workspaces private, by number. `gather` has the host take open edits into commits
  (`Settles`), then fetches each file whole (`Peer::fetch_whole`): every version its history lists, and what it
  holds for good, which of an account on a server only the server knows (`Query::HeldForGood`). It lists again
  until the server has nothing newer. What it fetched stays in the store, so after a stop it goes on from
  there. What the host takes into commits includes the edits a kill left on this device alone (`Peer::unsealed_here`),
  of a block that stays too, as they would go with the account. A file that can't be had, that others don't stop
  writing to (`TRIES`), or a block with changes that do not read, that no commit takes or that the
  server doesn't take is named (`Lacking`), and nothing is detached. Where the server lost what it
  lists (`Why::Lost`) nobody can have that any more, and the person can go on without it: a file
  whose newest version is whole is given without the older one that is gone, any other stays out,
  and what lay in it goes to Unfiled, or to the trash if it was there. `detach` then gives the local
  account everything in one write (`Peer::carry`), what lay in My files and Unfiled in its own,
  under a new data key, so that what is written here later opens to nobody the file was shared with.
  The
  versions the server thinned the history between are named by no commit that is here, so the local
  account keeps their list (`Table::Older`), written after the rest, as is that a chat is only read: cut off
  between, the next try first forgets what the local account got. It keeps who the account was too (`Peer::keep_former`), whose entries say "You".
- **Links** (`contacts.rs`): `make_link` and `invite` make a contact link or an
  invitation, and `open_link` and `accept_link` read and accept the kind the
  caller asks consent for (`Expected`), refusing the other, and answer the
  `Link` with its owner's card; accepting an invitation pins the
  escrow key it carries. Agents are members: `Peer::members` lists them with
  their creator, and `Peer::remove_member` removes one.
- **What is kept has forms of its own** (`refs/kept_ops.rs` for what waits,
  `refs/kept_rows.rs` for the rest), never the protocol's types, which change with the server: it
  may be days of work made offline, and an update has to read it. What a publish says of its block's journal is the exception, let go of whole by a build
  that writes journals another way: the commit says itself what it counts of them, and is no longer
  taken to be in the server's journal. So is the operation of a lowering whose answer never came
  (`SentLowering`): its signed records say whether it landed. An operation that
  does not read all the same (`Op::Unread`, a newer build's or a damaged one) stays as it is: the
  drain says `Drained::Unread` of it and holds back what was made of its block since, the block's
  making and what was made in it if that waits too, and sends the rest. A newer build's waits for
  the app's update. A damaged one nothing ever sends: `Peer::unsent` lists its block
  (`Unsendable::Damaged`) though all of it stays in the outbox and shows as it is. One that reads but
  whose commit or content doesn't, or is gone from this device and the server alike, is the same once
  a drain met it (`Refs::found_damaged`), unless the server's head holds it. What was changed since
  waits behind it, even where that reads: sent without it, a merge would drop what only it changed.
  `Refs::goes` alone says what a discard takes, given what the person was shown: for damage that, what
  was changed since (but no move, where a commit is damaged) and every edit no commit holds; and where the making of the block is what is
  damaged or was set aside, the block itself and what was made in it (`Goes::whole`). `Refs::discard` takes it in one
  write, before memory changes. What a replica still holds of it must not come back: nothing of the
  block is kept or sealed until the host says that it is gone (`Peer::replica_gone`,
  `Replicas::let_go_of_discarded`), and a seal begun before is dropped as it ends (`Refs::discards`).
  A block whose making is damaged is listed only once the drain asked the server for it
  (`Peer::drain_unread`), which may have taken it, its answer lost: then the making is settled, and
  nothing goes. A local account takes a damaged creation as final, as it does any. How a form may grow
  is in kept_ops.rs. `BlockParent`, `Access` and `Unplaced` are be-block-graph's own, used by all that
  is saved.
- **A row that does not read costs no more than what it is of** (`Table::unread`, `State::load`): it
  goes and is had again where something else has what it holds, a server or what it was worked out
  from; else it stays as it is, nothing is written over it (`Unread`), and its block does not open
  (`Peer::unread`), says why, sends nothing, and takes nothing of its log (`Peer::log_held`). A
  newer build's stays in either case: what is had again meanwhile is held in memory alone, so while a
  newer build's listing is kept an older one shows no files offline. A write over a row that nothing
  else has fails, with all that was to be written with it (`Refs::write`), so `Peer::seal` and
  `Peer::define` refuse such a block before anything of it waits (`Refs::check_reads`).
  A block whose summary does not read is never answered as missing, which would have it made anew:
  `Peer::summary` fails, and the listing it lies in says that it lacks one (`Listed::lacks`).
  Edits no commit holds yet are of formats any update may change, so their rows say in which form
  they are (`EDITS_FORM`). Damaged, they close their block, which is listed among the unsent edits
  (`Unsendable::Damaged`), until the person discards them: every edit of it no commit holds goes then
  (`Refs::goes`), and it opens as it was last sealed. What else of it was not sent is
  listed after. Edits set aside stay, and hold
  nothing up. An announcement that was still to be sent stays until the person is told of it
  (`Peer::holds_unsent_notices`). Only what judges every block closes the organization: whom the
  account trusts, its session, a row whose key does not read.
- **`Peer::drain`** publishes the outbox in order once attached and reports a
  `Drained` per block. A rejected publish whose remote head already contains
  the commit is settled, not diverged; an entry is settled once a published
  head descends from it. `Peer::reconcile` finishes a diverged block, answering
  `Reconciled::Merge` when the replica host has to merge. A commit sealed
  offline under a key the logs now show outdated is sealed again under a new
  epoch and sent (`Drained::Resealed`), or set aside (projects/be3/guides/blocks/keys.md,
  "Outdated epochs"); while a log it is judged by is short of a lowering this
  device sent, or unsure of one, it is tried again at the next drain
  (`Drained::Failed`), and set aside after `peer::WITHHELD_DRAINS` such drains
  in a run.
- **The unsent area.** A block whose access is refused (on a publish, a create,
  `summary`, or a drain refused `PermissionDenied`/`BlockNotFound` after
  re-reading the summary) moves its entries to `Peer::unsent`;
  `restore_unsent` brings them back, `discard_unsent` deletes them (with the
  refused entries of its log, which `expire_unsent`, on a company's timer, keeps), and
  `UnsentBlock::access` says whether it may be edited again: as its summary
  says, or for one made here that the server never had, as making it in its
  parent would give now, its parent judged the same way when it waits too. It is none
  while no summary says so, which never counts as lost; a parent's summary is kept as
  long as something waits to be made in it (`State::places_to_make_in`).
  Entries said in the log of a block the server has are not moved with them: the
  drain has each refused on its own (`Peer::not_appended`).
  A block set aside before the server had it and what was made in it go only
  together (`UnsentBlock::made_in`): restoring any of them restores them all, and
  discarding the topmost discards them all. One moved out goes by itself: a creation
  goes to where its block is as it is sent (`Peer::goes_to`), made again for there.
  Under the id of a block someone else made, only what was written in it here waits, not
  the creation (`Refs::put_aside`): the server has the block, and what is made in it goes there.
  `UnsentBlock::belongs_to` names the block one its parent holds by metadata (a
  search index, a thumbnail, settings, an edit kind) belongs to: be-host-stack's
  `unsent` lists a row for each block a person knows, with those folded into
  their parent's and what was made in a block that waits into that block's
  (`UnsentEdit::made_in` counts it), and its Restore and Discard act on the whole
  row. Each block that goes there is told as a notice once, and several that go together as one
  (`worker::newly_aside`): more set aside of a block listed already says nothing. A company's timer goes by `UnsentBlock::since`, which those start again
  (`State::lost_again`), as does more set aside of the block, and a block waits for the
  newest of what was made in it (`worker::expired_unsent`).
  `PendingCounts::unsent_revision` moves whenever what `unsent` lists may have
  changed, a commit set aside onto a block already there or its kept edits
  changing included: the host reads the list again on it, not on the count of
  blocks, which those leave as it was.
  A commit set aside, whatever for, is not the block's local head any more, unless
  the server does not have the block: a replica on it rejoins on the server's
  head (`Refs::left_aside`).
  A create refused for any other reason (over a quota, too large) is set aside
  the same way, so nothing waits behind it, with the code it was refused with
  (`UnsentBlock::refused`, `Drained::SetAside`): the host shows it, an
  organization's lost-access policy never deletes it, and cached listings leave
  it out. What is made in it, before or after, is set aside with its refusal. A create, move or
  definition the server's store fails on, or that it asks to be sent slower
  (`ClientError::is_for_now`), waits for the next drain, as a publish does. A publish
  refused as a change the server will never take (`InvalidRequest`, `ObjectTooLarge`,
  `CommitAhead`) is set aside the same way rather than sent again every round. The server has that block, so it stays in the files, shown as the
  server has it without the refused edit (`Peer::refused_creation` tells the two apart), and
  what is made in it is sent. Only what goes on the refused commit is set aside with it
  (`Refs::set_edit_aside`), a commit sealed on it before its maker heard so included
  (`Refs::goes_on_refused`): the local head goes back to the newest commit still waiting, or
  the server's, and a move or an edit made beside it is sent. An open replica on such a
  commit rejoins on the server's head (`Replicas::leave_refused`), and counts as unsealed until
  its module says what it holds there (`Open::leaving`), so the device is not in step without
  edits a seal taken back held. A merge refused so takes
  the waiting commits it brings in aside with it, as they would be merged the same way again,
  and while it waits the drain sends it in their place (`Refs::merged_by_waiting`). Only the
  drain settles what a merge outside a session is refused for (`Replicas::merge_diverged`). One whose
  head on the server does not read, or is no longer whole there at two drains in turn, combines with
  nothing: what this device made waits and the person is told (`Host::uncombined`).
  A commit whose edits the server's journal holds (`InJournals::journaled`: a seal of the
  server's order, an open replica's merge of one, a merge of such seals alone) is taken back
  instead, in the drain (`Drained::TakenBack`) or as it is published
  (`Peer::take_back_refused`), since a copy set aside would keep them twice. One
  rejected for another head (`Refs::withdraw`) is taken back too. An open replica may be on
  either, by a merge of it that waited and then went the same way: the server has none of it
  (`Refs::taken_back`, `Peer::left_head`), and the replica leaves it. One rejected is the
  server's after all once a merge that holds it is taken (`Peer::settle`). The replica makes
  no other seal or merge of the same until the order goes past it
  (`PublishOutcome::Refused`), as its next edit may make the content pass, a new lease (a
  reconnect) or other metadata for the block (`Replicas::described_anew`). One the drain took
  back it makes once more on the server's head, and so hears itself what the server says; of a
  block no replica here holds the lease of, the stack tells until that head moves on
  (`Shared::refused_seals`). `CommitAhead` first stamps the block's waiting commits again
  by the server's clock as measured now (`Peer::restamp`): those too late move back by
  as much as the newest must to be the latest the server takes, keeping order, spacing
  and change ids, through the same rewrite a reseal makes (`Drained::Resealed`,
  projects/be3/guides/blocks/keys.md, "Outdated epochs"), and the publish goes once more; only a
  second refusal sets it aside. While this device's clock itself is too far ahead
  (`Peer::clock_ahead_of_server`) nothing refused so is set aside: it waits in the outbox, as
  after a full quota, and each drain first measures the server's clock again, so the first one
  after the clock is set right stamps and sends it all. The rewrite is taken only while the outbox still holds
  the commits it read (`Refs::replace_publishes`), else it reads them again (four times
  at most, then the drain counts the block as failed and tries again next round), so a
  seal landing meanwhile is rewritten with them. The refs keep what replaced what
  (`Table::Replaced`, across restarts): a seal made on a replaced commit is refused as
  it is queued (`Pushed::OnReplaced`) and `Peer::seal` puts it on the replacement, and
  `Peer::resealed_as` names what a commit replaced for the host's replicas. A refused
  move or define puts back the summary the server has at once, with what still waits of
  the block laid over it (`unchanged`, `Drained::Refused` with `restored`).
- `Peer::pending` counts outbox operations, local commits, their blocks and
  unsent blocks.

## Tests

The round trip through a real server is tested in
`projects/be3/crates/be-block-client/src/tests/`, with `Harness` in `src/tests.rs`.
