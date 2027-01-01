# Type modules

A block type lives in its app's *type module*: a pure wasm guest
(projects/be3/guides/app_libraries.md, Pure guests) holding the device's one replica of
every open block of its types (content, live session, undo stack), which
talks to its host only through typed operations. be-host's peer, `be` and
`be sync` hold every block through these modules (projects/be3/guides/blocks/host.md). An app names its module in its manifest's
`block_types` (projects/be3/guides/adding_a_block.md); the types the block stack reads itself
(`projects/be3/crates/be-sdk-type-host`) run in process.

- `projects/be3/crates/be-sdk-type-api`: the protocol, `be3:block-type`: `#[interface]` modules
  (`host`, which a module imports, and `replicas`, which it exports; be-wasm-interface's
  crate docs give their rules) and the types they take, in be-wasm-schema's format, with
  `executor` running a module's `replicas`. Where the protocol carries a type the block
  stack already has, it takes that type, which derives `Schema` where it is defined, so
  host and module hand the stack's values across unconverted: be-block-content's log
  types (`LogItem`, `LogPage`, `Signer`, …), `Announcement`, `Along`, `ChildChange` and
  `SearchDocument`, be-lib-parts' `PartRef`, be-block-protocol's journal,
  `Participant` and `SessionState`, and
  be-block-session's `Resume`. Since be-sdk-type-api depends on be-block-content,
  be-block-content stays free of any GUI framework, like the protocol itself.
- `projects/be3/crates/be-sdk-type-guest`: the replica library a type module links. It holds
  a block's live session and undo stack as one deterministic state machine
  that every `Document<R>` and `Blob<K>` works with unchanged.
- `projects/be3/crates/be-block-type-host`: the host half every host shares (Hosts, below).

A type module is pure Rust and small. It builds for `wasm32-wasip1` with the
apps (projects/be3/guides/app_libraries.md, Pure guests) and runs as a pure guest
(`be_wasm_host::Host::pure`), answered only a few WASI calls, so it links no C
or C++ and no crate made for hosts. Its types crate depends
on `projects/be3/crates/be-block-content` (`BlockContent` and the traits beside it,
metadata, `Root`, blobs, settings kinds' `Layered`) and never on
`projects/be3/crates/be-block`, which holds the types the block stack reads itself and their
heavier dependencies, such as the search index's. What a type needs that
only be-block has moves to be-block-content, or out of the type.

## Operations

Every protocol a guest, its host or a server speaks is an `#[interface]` module in Rust
(be-wasm-interface's crate docs give its rules), but the GPU, which is WIT for good
(projects/be3/guides/app_libraries.md, The gpu).
None has a component model underneath: guests ride the pure-guest ABI
(projects/be3/guides/app_libraries.md, The raw app interface).

An `async fn`, a `fn` returning `Stream<T>` or a `#[resource]` is an *op* of the be-wasm-ops
kernel: arguments in a frame, answered later by whoever holds the other `Connection`, and
cancelable (projects/be3/decisions/guest_calls_are_async_ops_except_local_ones.md). Only the GPU's
calls return into their caller synchronously, which only a host on the guest's own thread can do.
An `fn` that answers nothing *tells* the guest's host something: its `Start` is sent and nothing
ever comes back. Make a call that only informs the host one of these, since an answer nobody waits
for costs its caller a step.

### The kernel

`projects/be3/crates/be-wasm-ops`: a `Connection` per side exchanges five frames (`Start`,
`Yield`, `Complete`, `Cancel`, `Credit`). Every op but a told one ends with
exactly one `Complete`, also after a `Cancel`, which is only a request: the callee answers
`Canceled` or the real result. An op started under a parent is canceled when
the parent ends. A frame is its head (`FrameHead`: which frame, its op, a start's parent and
method) behind a byte of its length, then what it carries (arguments, an answer, a stream's
items) as its sender encoded it, so a hop that only relays reads the head alone. All of it is in
be-wasm-schema's format, stable only within one source tree. A stream or a resource that ends
well ends with `Outcome::ended()`, no bytes, as nothing decodes an end.

Streams are back-pressured by a window of items and bytes; out of credit the
producer's send answers `WouldBlock` and the producer keeps the item: in an `Outlet`, a
queue bounded in items and bytes, or, for a value of which only the latest counts, in a host's
`watch::Watch`.

`be_wasm_ops::guest` is the guest's single-threaded executor: a step takes the
host's frames, runs every task they wake until none is ready, and returns
the frames to send, so a step is deterministic. A task woken between steps (a channel
sent on outside `step` and `enter`) only waits in the ready queue: what woke it calls
`Executor::ask_if_owed`, which asks the host for the step that runs it. A guest that looks at
what changed after each step (the block stack's) asks `Executor::take_called` whether one could
have: not where only tasks started with `spawn_beside` ran, which tell of what they did
themselves, or calls that only wait to answer (`waiting`). A call has happened once the
generated function returns (it queued the `Start`); dropping its `Pending`
only asks to cancel. `Pending` is `#[must_use]`: `.detach()` says nobody
waits for the answer.

### The macro

`#[interface]` generates, per interface, the guest's calls (`guest`), what its host takes them
as (`embed::Call`, one case per function, accepted with a `Reply` or `Producer`) and, for an
exported one, the `Guest` trait the guest implements. That trait's methods return
`be_wasm_ops::guest::LocalFuture<T>`, a boxed future: an `impl Future`
returned from a trait method gets synthesized associated types, which
rustc's parallel front end (`-Zthreads`, off since) numbered nondeterministically, so
callers in other crates failed to compile (an ICE, or a wrong type). The same
holds for any hand-written trait used across crates: return a boxed future
from its methods, not `impl Future`.

Traps:
- A `Reply` dropped unanswered answers `Unanswered`, so a forgotten answer is
  an error the guest sees rather than an op left open.
- `fn f() -> Watch<T>` is a stream with room for one item, for a host that merges what came
  meanwhile into the next (`be_wasm_ops::OpKind::Watched`). One of no arguments has a type that
  names it (`be_wasm_ops::Watched`), which be-sdk answers as a `Live`
  (projects/be3/guides/apps/host_services.md, "Watches and host calls").
- Ids and access levels have one shape everywhere: `be_wasm_ops::ids` holds `Uuid`, `Hash` and
  their named aliases, `be_wasm_ops::access` the levels.

### Network interfaces

`#[interface(package = "...", network)]` generates a client and server that talk over a socket
(`projects/be3/crates/be-block-protocol`): only async functions and streams, no resources;
`client` functions over any `be_wasm_ops::net::Caller`, with
`net::Peer` as the usual one. A server answers through `peer.lock()`, a guard
that sends what it queued when dropped; holding it across an await blocks
every other task on that peer. A `Canceled` event may name an op already
answered, so a server ignores ones it does not know.

## The protocol

The module imports `host` and exports `replicas`. `replicas.start()`
comes first: it answers the module's types, each with everything the host
keeps about it (`type-info`: its schema, plain form, blank content and that
content's description). Its randomness (`random_get`, which getrandom and std's
hash keys read) is its host's, from a seed be-block-type-host draws afresh for
each start (`Host::with_seed` natively, `WebGuest::start_pure` on the web). So a
hash map's iteration order differs on each start: it must never reach content, a commit or an
answer, which another peer or a later start must reproduce.

Stateless requests (`merge3`, `merge-parts`, `describe`, `to-file`,
`search-text`, `places`, `unread`, `claims`, `apply`) are answered in the step that asks,
except `merge-parts`, `search-text` and `unread`, which may read parts first
(below, "Merging by parts").

`unread` counts what the account has not read in a commit
(`be_block_content::Unread`, registered with the type's `unread` part in
`be_block_types!`): the type names the owner-only settings kind it keeps the
account's read places in (`type-info.reads`). `places` picks each block's own
place out of the account's layers of that kind, lowest first, in bytes only the
type reads (`Unread::Place`, encoded), and `unread` is handed the commit as
the type loads it with that block's place alone, so the host counts a block
again only when its head or its place's bytes move. Its manifest
says `counts_unread`, so the host starts the module for a row before anything
else asks it; be-tool-cli's
`a_manifest_says_which_of_its_types_count_what_is_unread` holds the two in
step (projects/be3/guides/blocks/host.md, "Unread counts"). `apply` is how a host that publishes commits rather than joining a
session edits a block (`be sync`, version control).

`search-text` answers a commit's searchable text for the search index
(projects/be3/guides/blocks/host.md, "Search"): `BlockContent::search_text`, whose default answers nothing,
so a type that does not implement it is not content-searchable; a `Document`
answers `Root::search_text_in`, handed `indexed` too. Each `SearchDocument` has a key stable across
edits (empty for a block that is one document), the part its text came from
if it is one, an optional name of its own and its body. The type is handed
`keys` (the documents asked for, a snippet's one) and `indexed` (parts the
index already holds text from) as sets, to spare work: a type that loads only
its first part reads only the parts asked for and not yet indexed (`Sections`
does). The host, not the type, enforces them: `Replicas::search_text` hands
the commit as the type loads it (`type-info.first-part`, `Kind::load`, which
the merges load by too), drops documents outside `keys`, drops a `source`
that is no part of the commit, and refuses an answer naming a key twice or a
document with neither text nor an indexed source (`NotSearched::Type`; a failed read is
`NotSearched::Read`). Text, in any language, answers one document, or one per
part for a text saved in parts (`Document::text_parts`), keyed by the part's
hash, and one per seam between two parts holding the text either side of it,
keyed by both parts' hashes, so a phrase across two parts is found. A part's
document leaves out its body when the part is in `indexed`, a seam's when both
its parts are, so reindexing a long text after an edit reads the part it
changed and the seams beside it. A body sent for an indexed source is kept:
a seam's key is new when the part before it changed.

Each open block is a `replica` resource; every call the module makes for it
has the replica as parent, which is how the host knows the block. What the
host owes a replica (be-sdk-type-api documents each call):

- **Time.** The replica never reads a clock. The host yields its clock on
  `host.clock` whenever it moves, and stamps each `message` with `at`, since
  the clock stream is credit-limited and can arrive after a later message. A
  test moves time by yielding. A `sleep-until` a moment the clock has reached
  ends on the host's next pass for it (be-block-type-host's
  `Module::advance`) whether or not the clock moved, as a held clock (a host
  test's stopped clock) may never move again, and the clock is yielded again
  with it: a module runs its timers as a clock value arrives, not as its sleep
  ends.
- **Opening.** The host calls `head-moved` for every head landing after the
  one in `opening`; the replica does not reconcile on opening. After a
  reconnect, `reopen` starts the replica over and the host replays what it
  kept and re-asks what was unanswered. It keeps each local edit (an editor's
  message, a `change`) until a status covers it: `status.taken` counts the
  local edits the replica took since it opened, so a status made before it
  took the latest does not let the host drop them; `sealed-taken` says how
  many of them its head holds (all once it is clean) and `journaled-taken` how
  many the order holds, so a reopened replica is given only what neither holds
  (projects/be3/guides/blocks/host.md, Opening again). A replica submits local edits in the
  order it takes them, which keeps both counts exact, and one opened again skips
  any it is given that the order holds by its origin (below, "Peers"). A
  message a tentative gesture holds is no local edit until its layer commits
  (below, "Tentative gestures"). The host
  numbers each
  opening (`opening.epoch`) and ignores a status whose `epoch` is not the
  current one: an earlier opening made it. The host answers every call a
  replica made all the same, and the module drops what answers an earlier
  opening, but for a call made for an editor (a read of the log, a part put,
  an append, and the part reads of a range it reads, which fill that range as
  planned against the content it was asked of): the next replica takes those whose
  editor has not detached (`Carried::asks`, `Carried::ranges`) and hands each
  answer on to its editor alone
  (`AnyReplica::late`), so none is made twice, and a page of the log read before
  it opened never undoes a redaction it has since taken. A released replica's
  calls carry to no replica: its editors are gone.
- **The order.** `submit` hands the session's order a submission and answers `held` once the server
  numbered it, `kept` when this device numbered it offline, `not-taken` when the server refused it
  for now (a full journal) or it failed before it was sent, so the replica sends it again once a
  seal trims the journal, once the device goes offline, or after a while (`Sent::not_taken`, as nothing
  else may tell that the cause passed), `unanswered` when
  nothing says whether the order holds it (the connection went before the answer), so it waits until
  the replica opens again, or `refused` when this account may not edit the block, which the replica
  gives up as one the order passed over. A submission carries the opening that made it (`epoch`), as
  `publish` and `keep-carried` do: the module runs apart, so a call an earlier opening made can
  reach the host after it opened the replica again. Such an operation goes unanswered and is never
  sent, as the opening gave its edits again and the new replica submits them under its own counters,
  which the server could not tell from the first; its other entries (a stash to keep, a reload) go,
  as no opening makes them again. Such a `keep-carried` is let go, and such a `publish` goes but
  answers the earlier opening alone. Every replica hears what is numbered through
  `replica.sequenced`, in order, its own too. The host keeps what it hears in this device's journal,
  and opens a replica again (rejoining) when it fell behind what the server sent, or when it asks
  (`rejoin`): a replica that hears of a seal it cannot place (of another order than its own, or one
  a replacement it applied is newer than), or that gave up on what the journal names, cannot say
  what the order goes on from. It sends and seals nothing until it is opened again, and asks again
  on a timer (`rejoin_retry`). A join that fails while the host stays connected, the first or a
  later one, is told to the replica (`replica.rejoin_failed`), which asks for it again on the same
  timer and goes on editing and sealing meanwhile. One refused as this account lost the block is
  not: the host gives the replica a made-up session until the account has the block back.
- **What the server holds.** `publish` answers `kept` for a commit sealed on this device alone
  (offline, or behind others in its outbox), `drained` says those commits
  reached the server, or with `refused` lists the commits it refused (set aside, or
  left in the outbox to be tried again), and
  `opening` says whether it opens on a journal this device numbered offline (`journal-kept`),
  whether the device still keeps commits of the block (`commits-kept`) and which
  refused ones it holds (`refused-commits`). The replica tells editors from these what the
  server lacks (projects/be3/guides/blocks/apps.md, "Sending").
- **IO.** `load`, `publish` (a compare-and-swap on `expected`), `stash` and
  `resume-session` are async imports the host completes. `publish` answers a
  `publication`: its outcome, and for a commit published, kept or unchanged
  what each part of `content` was saved as (`saved`, read from the commit's
  outline on this device), which the replica hands its content
  (`BlockContent::saved`) so its next save reuses them. `refused` says the server will
  never take that content: a holder makes no other seal until the order holds more, and tells
  the person once. A replica waits on
  one answer at a time. `load` answers a commit's stored form with the parts it
  was saved in (`loaded`, which becomes a `be_lib_parts::Stored`), only the
  first part's bytes for a type that loads only that (`be_block_content::Loads`).
  It fails with a `load-error` (`be_sdk_type_api::LoadError`): `unreadable`
  for content that was had and does not read, on which the replica opens no
  content and tells its editors so, with whether a newer build reads it; `unhad` and `gone`, told the
  same, for content that is locked or gone for good; `not-yet` for a load that failed otherwise (a
  replaced head the server dropped, a lost connection, a busy server), on which an opening
  stops waiting and stays unopened (`not_yet`): it answers jobs as an
  unreadable one does (Close releases, content and seals answer unknown,
  changes are not made), tells its editors nothing, and the host opens another
  replica as that may have passed (projects/be3/guides/blocks/host.md,
  "Blocks saved by another build"). `read-part` reads a range of a saved part, which a replica answering an
  editor's `Read` uses outside that one-answer rule (projects/be3/guides/blocks/apps.md,
  "Reading a range"). `written` carries the parts a save keeps as they were as
  `reused`, so such a replica saves without the bytes it never loaded.
  A `part-writer` uploads bytes as a part of the block before an operation
  names it (below, "Parts named by hash").
- **The lease, relaying and reports.** The host passes on the session's lease
  state, relays `send`s to peers or editors, and stores what the replica
  reports (status, description, history, conflicts, errors).

### Parts named by hash

An operation can carry a part by its ref instead of its bytes: the search index's
writer adding one, an edit too large to relay.
The sender makes a `part-writer` under its replica and writes the bytes to it a
piece at a time: be-block-type-host serves each writer with a task of its own
holding a `Peer::part_writer`, which seals each chunk under the block's current
key as the bytes end it, so neither side holds the whole part. `finish` seals
the rest, has the server hold the part for the block (`Peer::hold_part`:
`Op::HoldObjects` with `Hold::UntilCommitted`) and answers the `part-ref` once the
upload is done; a write that failed fails `finish`, and a writer dropped before
`finish` lets go of the writer. What a writer sealed is pinned while it is open
and, once finished, in the replica's reach until a commit reusing the part is
sealed here (a publish of the replica's, or a merge of the block by
`merge_diverged`) or the replica goes; a part a long-lived replica writes and
never seals into a commit here stays pinned that long. After that, or once
dropped, it is left to the vault's collection (projects/be3/guides/blocks/client.md, "Unnamed
parts"), which removes it here unless something on the device names it, and
leaves it while the block keeps edits that may. A writer takes its block's
sealing key once, as it starts, so a key that rotates mid-write seals the whole
part under the old key, as a whole put begun just before the rotation would; a
commit that reuses it seals it again under its own key
(`Peer::write_content_under` fetches and rewrites a stale part), and until one
does, the part is readable with the old key, which a member the rotation removed
still holds. Nothing handles that yet: a module's writes are short-lived and the
server's access checks stand. A writer may hold at most `UNSEALED_WRITES`
(8 MiB) unsealed in the host: a write past it, made before earlier ones were
answered, is refused and the writer let go of. Only then does it send the
operation, with that ref (a `be_block_content::PartRef`) in its own payload. The
hold ends when a commit of the block that uses the part publishes, or once
`upload_grace` passed, the block's journal holds no entries (an uncommitted
operation may still name the part) and its base names none of the part's objects
(`JournalBase::parts`). A type's part is put by an editor:
`EditorMirror::put_part` (`FromEditor::PutPart`, answered `ToEditor::PartPut`
under its token), which the replica turns into its `Effect::PutPart`, which the
module's runner feeds to a writer as one write (an app frame carries the bytes
whole anyway). `LiveEdit` has no hook for a replica to put a part of its own;
the replica puts only an oversized operation's bytes. The block must be on the
server: a block made offline, or one whose replica has not joined yet, is
refused.

Each replica that applies the operation keeps the part in its parts as
`Part::Reused`, so whoever commits next saves a manifest reusing it, uploading
nothing (the server holds it, so `Op::ReserveUploads` asks for none of it) and
downloading its nodes, never its chunks: its top object to learn its key, and
the rest to list the commit's objects. That needs the server, so a holder
offline cannot seal a commit reusing a part it never fetched. A type that only
keeps the part (the search index) never reads it. A type that can rebuild the
bytes from what it has puts a hash of them in the operation, rebuilds them on applying it
and keeps them when they match, answering reads of the part from
`BlockContent::reused_bytes`; when its encoding differs (another build) it
keeps nothing and reads go to `read-part`. Such a type loads only its first
part (`Loads::FirstPart`), so `encode` never needs the bytes. It takes its
parts' refs from what it loaded (`from_stored`'s `Stored::root`), never from
refs it wrote into its own bytes: after a rotation a save reseals a reused part
under a new ref.

An edit too large to relay is the other kind: the part is the operation's own
bytes, not a part of the content, so the session carries it rather than the
type (below, "Peers"). Hosts: be-block-type-host serves the writer as above;
be-sdk-test's store refuses at `finish`.
Tests:
`be-sdk-type-guest/src/tests/an_operation_adds_a_part_by_its_hash.rs` (the
flow), be-block-type-host's `a_part_a_module_writes_in_pieces_is_held_and_read_back_whole`
and its `a_part_writer_*` tests (a writer dropped unfinished, open across a module
restart, written too far ahead), whose module makes writers when told (`Writing`), be-host-stack's `a_part_an_editor_puts_is_held_for_its_block_once_the_server_has_it`
and be-server's `a_part_held_until_committed_lasts_until_a_commit_takes_it_or_its_grace_passes`.

### Signed logs

A type with `type-info.log` keeps a signed log beside its content
(projects/be3/decisions/a_blocks_records_that_only_grow_are_a_signed_log.md;
projects/be3/guides/blocks/client.md, "Signed logs"): content is what anyone with Edit may
rewrite, a log what its authors add. A types crate
says so with `be_block_types![T { log }]` (`Registration::log`), and the
content implements `be_block_content::LogFold`: how an entry
(`be_block_content::LogItem`: place, id, author, arrival, the app's bytes and
who signed them, `be_block_content::Signer`) changes what the content shows.

- **Appending.** An editor sends `FromEditor::Append` (`EditorMirror::append`,
  `ContentProjection::append` in be-sdk); the replica calls `host.append`
  with the bytes alone and what goes along with them (`be_block_content::Along`:
  the push the entry announces, an entry it takes back), and answers
  `ToEditor::Appended` with the entry's id and, once the server took it, its
  place. What goes along waits in the device's outbox with the entry and is
  done once the server takes it (`Peer::append`): the push is sent, several
  from one drain as one, and the entry taken back is redacted. The host signs them
  for the person as the module's app (`be_block_client::Said::hash` with the
  module's source name, `Modules::name`) and hands them to `Peer::append`, so
  a module never holds a signature: it cannot skip signing, sign as anyone
  else, or make an entry that verifies as another app's. Only that app's
  editors may ask: be-host-stack relays an editor's messages with its app's
  id (`from_editor`, `Replicas::relay_from_app`), and an `Append` from any
  other app's editor is answered with an error and goes no further. The
  module is sent each message as the host decoded it, so it acts on what the
  host checked, and a message the host cannot decode goes no further.
- **Hearing.** A replica of a type whose content folds its log
  (`LogFold::FOLDS`) reads it as it loads, a page at a time to its end
  (`host.read-log`, which follows the log); one whose content folds nothing
  (chat) reads and keeps none of it, and its editors read what they show. It
  hears what is appended through
  `replica.logged`, every device's own included, which the host takes from
  `Event::Appended` once `Peer::logged` proved it (`Replicas::appended`) and
  hands on with who signed each, judged by its arrival (`Peer::verify_entry`,
  asking about an author it cannot tell of once a page; `bad` for an entry
  whose payload opens to no salt). A push told after a read already moved
  the head past it is still handed on, as read again against the kept head,
  and the replica drops what it holds. A redaction told
  (`Event::Redacted`) drops the payload this device kept (`Peer::redacted`)
  and hands the replica the entry as it is now (`Replicas::redacted`),
  which it takes as told better. Neither is kept for a replica opened again, which
  reads the log afresh. A first read that fails (a restart, offline) is no
  error, and the replica describes its content without the log until it
  hears entries. A follow ends with its connection, and a read made offline
  makes none: as the device connects, the host reads each open replica's log
  on from what the replica was handed (`Open::handed`, `Replicas::follow_logs`),
  never from the head it kept, which any read moves, and which follows it again
  and hands on what was appended meanwhile. More than a page behind, it hands on
  the newest page alone, which leaves a gap that its editors, or a replica that
  folds the log, read. One the server refuses for now is made again after a
  while (`Replicas::follows_at`). An editor hears each entry as
  `ToEditor::Logged` and reads more with `FromEditor::ReadLog`
  (`ToEditor::LogRead`, whose `LogPage::kept` also names the entries this
  device appended that the server has not taken, read from its outbox, and
  `LogPage::refused` those the server refused, which the device keeps with
  why until let go). An append the server refuses answers `not-appended`
  naming it; one a drain refuses reaches each open replica as
  `replica.refused` (every refused entry the device keeps, which it hands
  its editors as `ToEditor::Refused`); an editor lets one go with
  `FromEditor::LetGoRefused` (`host.let-go-refused`).
- **Folding.** The replica and each `EditorMirror` keep the entries they
  heard or read by place, each id once at its first place
  (`editor::take_logged`), so an entry a server serves again under its id is
  never shown twice, and the place a repeat takes is held as skipped
  (`editor::HeldLog`); one held is replaced when told better (`Unknown` to a
  verdict, or `Redacted`), never by `Unknown`. An editor holds the latest
  `editor::LOG_HELD`, and every entry from where it paged back to (a read
  from before all it held), so scrolling back is never trimmed away; the
  floor never rises while the editor is open, so what it holds grows with
  what it paged back to until it closes; be-sdk reads them through
  `ContentProjection::with_log`. The replica describes its content with the
  log folded onto a copy of it, in the log's order: the run of entries from
  the log's start it holds, up to the first place it lacks (stepping over
  skipped ones), reading on past a gap it hears entries beyond, and never an
  entry signed as nobody's (`Bad`); a type decides what the other
  verdicts count for. It keeps the folded copy and folds entries that follow
  on onto it, folding from the start again only when the content changed or
  an entry it folded is told better. What it commits never holds the fold.
- **Search.** What each entry changes in the type's searchable text is the
  type's (`LogFold::search`, `replicas.search-log`): the document of an
  entry, its own or one it names, now says some text or is gone. The host
  keeps a change to another entry's document only when both have the same
  author (`Replicas::search_log`), and indexes them as documents of their own
  (projects/be3/guides/blocks/host.md, "Search").
- **Unread.** A type that counts what is unread (`Unread::count_unread`) is
  handed its log's latest entries, `UNREAD_ENTRIES` at most, with its content
  and place (`replicas.unread`'s `log`).
- **Export.** An export carries a type's log opened, each entry with its
  salt and its author's signature (`transfer::SavedBlock::log`,
  `Peer::export_log`), which verifies against the block it was written in
  wherever the file goes, with no key of the block (`Peer::verify_exported`);
  a redacted entry, or one this device could not open, is carried without
  what it said. An import keeps the entries as history in the new block's
  log, which a replica is handed with their original author and arrival
  (the file's word), verified against the block they were written in, and
  `LogItem::imported` naming that block, their place there and who imported
  them; one that may not be history here is `Bad` (projects/be3/guides/blocks/client.md,
  "Imports"). A type folds history apart from the block's own entries, by
  its places there, and `Replicas::search_log` searches it apart, so neither
  names the other. A duplicate starts an empty log.

Hosts: be-block-type-host's `Replicas`, be-sdk-test's store (one device, so
every entry is its own and verified) and be-sdk-type-guest's `Sim`. Tests:
`two_replicas_append_to_one_log_and_fold_it_in_one_order` and
`a_log_longer_than_a_page_is_folded_whole` (be-sdk-type-guest), chat's
(projects/be3/guides/chat.md), and be-block-type-host's
`what_a_module_appends_reaches_the_server_signed_by_the_host_as_its_apps` and
`only_the_types_own_app_writes_in_its_blocks_log`.

### Merging by parts

Outside a session (`Replicas::merge`, which `merge_diverged` and version
control's combine call, and `be sync`) the host merges a block with whichever
request its type has. `merge3` takes each side's whole bytes and answers
`merged`, the Rust `Merge::merge3` over whole values. A type that loads only its
first part and implements `be_block_content::MergeParts` registers it
(`Registration::merge_parts`, `be_block_types![T { merge_parts }]`), which sets
`type-info.merges-parts`; the host then calls `merge-parts` with each side as
`loaded` (the first part's bytes and the part list, or content not saved yet as
its bytes and no parts) and gets `merged-parts`: a `written` whose `reused`
parts the merge kept as they were, with its references and derived metadata,
and `conflicts`. `MergeParts::merge_parts` gets each side as `from_stored`
decoded it and a `PartReader`; a merged value hands unchanged parts back as
`Part::Reused`, so the commit uploads only what the merge changed. Equal refs
mean equal bytes, but not the other way round (a rotation reseals a part under
a new ref), so a merge that must know reads the bytes. The answer may reuse
only parts of the sides (`Scope::admits`); a merge that reused any other, or
whose reads failed (offline, a missing key), is not written: the read failure
comes back as the `ClientError`.

The in-session merges of a replica (a rejected seal, a head written offline, a resume that
finds the head moved) go the same way for a type that registered `merge_parts`: the replica
(`be-sdk-type-guest/src/replica.rs`, `Wait::Merging`) polls `MergeParts::merge_parts` itself, and
each part the merge reads goes to the host as `Effect::ReadPart` (`read-part` with the replica as
its parent, which fetches a part the device lacks from the server). The merge waits while it is
read, and never resolves without its parts: a read that fails is asked again (three tries). A
merge that still cannot have a part, or could not be published, is dropped, so the replica's jobs go on, reported once
(`error`), and the lease holder tries it again as a `Job::Reconcile` on a timer (5 s, doubling to a
minute; a replica that stops holding the lease drops the timer), for as long as it fails: a
`merge_parts` error that always recurs (a corrupt part) is retried for ever at the ceiling. Until
it resolves the holder makes no due seal (it would publish on the old base and be rejected), and
a seal asked for (`Seal` once or rekey) is answered without publishing; the work stays unsealed
in the journal. While a merge waits, the replica's jobs (an
editor's edit, a peer's operation, a close) queue behind it and then land on its result.
`merge_parts` must await only the `PartReader` reads it asks for: a merge that waits for anything
else is reported and dropped, since nothing would wake it. A type without `merge_parts` merges at
once with `Merge::merge3` on the values it loaded, so one that loads only its first part writes
`merge3` over what it holds (`Sections` settles a part unloaded on a side by refs where they
settle it, and otherwise keeps ours with a conflict, never read). `merge_parts` must agree with
`merge3` wherever `merge3` decides without a conflict (`Sections` shares one function, `by_refs`,
between them).

**What a replica reaches.** A module serves every block of its type and may be
another app's code, so a replica's `read-part`, and the parts its `publish` and
`stash` reuse, are confined to its reach (`replicas::reach`): the parts of what
it loaded and put, and any part sealed under a key of its block or of a block
that content is sealed in (a checkout copy's repository), as a part a peer put
and names in an edit is: a block whose content the replica was handed is
reachable whole. A part of another block named by its ref alone is
refused with `OUTSIDE_REACH`, which a module serving both blocks, or a peer who
reads both, could otherwise name to show or write one block's bytes as the
other's (projects/be3/guides/blocks/keys.md, Keys are bound to blocks where the server
points).

**`read-part` under a stateless request.** A call a module makes while serving
a stateless request has that request as its parent (`ops::guest::request()`
with `with_parent`; `be_sdk_type_guest::request_parts()` is the reader). The
host serves only `read-part` there, and only of the parts of the `loaded`
content it handed the request: it asks with `Replicas::ask_reading` or
`Modules::ask_reading` and a `Scope` (`Scope::of` the sides), refuses a read of
any other part with `OUTSIDE_REQUEST`, and refuses every other call. Any
stateless request that hands a module `loaded` content asks this way, and the
scope answers what was read (`Scope::read`, `Merged::read`, `Searched::read`) and the first
read that failed. A scope whose asker stopped waiting goes when its request
completes or its module restarts. `be sync` hands base and theirs as their
commits' first parts and ours as the file's bytes, which have no refs, so a
type settling by refs reads every part theirs changed (and the base's); it
then reads the merged commit's reused parts whole, since it becomes a file.

Tests use the types in `projects/be3/crates/be-sdk-type-testing` (a dev-dependency only):
`Sections`, ten sections each a part after a header of their lengths, and
`Probe`, whose merge and search read a part its content names and make a
`part-writer` (a resource, whose methods the host must refuse too), so a test
sees the host refuse both; its search also
answers keys not asked for, a foreign source and a key twice. be-block-type-host's
`a_merge_over_parts_reads_only_the_parts_each_side_changed`,
`a_stateless_request_reads_only_parts_of_the_commits_it_was_handed` and
`search_text_reads_only_the_parts_asked_for_and_not_yet_indexed` and
`search_text_of_a_type_that_loads_whole_is_narrowed_to_the_keys_asked_for`, and
be-block-sync's `a_type_that_merges_by_parts_merges_edits_on_both_sides`.

## Peers

The server orders the session (projects/be3/guides/blocks/client.md, "Live sessions";
projects/be3/decisions/live_edits_are_ordered_by_the_server.md). A replica hands the order
each edit with the host's `submit`: a `be_block_session::Submission` (its id,
`origin` and a counter it never repeats; `base`, the last sequence it applied;
`barrier`) whose payload is a `wire::Submitted`, the entry and `through`, how many
local edits of the replica it holds. Every replica hears the order through
`replica.sequenced` and applies each entry in order, its own included; what it
hears early waits in `ahead`. Peers also exchange `SessionMessage`s outside the
order: presence, channel messages and held layers. The rules an agent most needs:

- **Entries** (`wire::Entry`): `Operation`, an operation's bytes or the part they
  were put as; `Reload`, a barrier at which the content becomes a commit: a
  replacement's stash, or the seal the session `restart`s from; `Keep`, a stash
  to keep in history. Every replica remembers a stash in `keep` until the holder
  seals it as a second parent. Each entry carries a `floor`, the last barrier, and every
  replica passes over an entry based below it, and one it cannot decode, alike,
  so their copies agree.
- **Own edits.** A replica applies its edit to `visible` at once and submits it
  once nothing of its own is in flight; what it types meanwhile waits in `unsent`,
  absorbed, and goes as one submission when the first comes back. One the server
  does not take while the replica is in its session (its journal is full) stays
  shown and kept, and goes again once a seal or a merge trims the journal
  (`submit_not_taken`). An entry of
  its own coming back is compared with what it submitted; another's numbered
  first goes beneath its unconfirmed edits (`LiveEdit::apply_beneath`, told to
  editors as `Beneath`).
- **Tentative gestures.** An editor's `Gesture::BeginTentative` opens a
  gesture whose edits are held (projects/be3/decisions/tentative_edits_wait_for_release.md):
  each is applied to `visible` and told to the editors, but kept in the
  replica's `tentative` layer, on top of `unsent`, never submitted or journaled.
  Every open tentative gesture of the block joins that one layer. A commit of
  one waits for the rest; when the last ends, the edits of those that committed
  move, in the order made, to the end of `unsent` (and become one undo step), and
  a cancel drops only its own. Peers' entries go beneath the layer (it is part of
  `local` for `apply_beneath`), an ordinary edit made meanwhile is queued beneath
  it, told to editors as going beneath it (`Landed::Under`, so none is shown the
  content afresh), and recorded for undo against the content without it, and seals, stashes,
  `content` and descriptions never hold it. An undo while it is held cancels all
  of it and does nothing else; its open gestures stay open, voided, dropping what
  their editors send, until they end them, but hold nothing: an undo or redo
  before then is an ordinary one. A redo is refused while the layer is held. A restart carries the layer
  after `unsent`; a gesture with an edit that does not carry, and every open one
  at a replacement, ends here: the editor is told `ToEditor::GestureEnded`, its
  later edits are dropped, and its `EditorMirror` answers with a cancel of the
  gesture, which ends it for `Holds` on both sides. `Holds` cannot see a gesture
  the replica ends so (it ends in a job, not at a message), so until that cancel
  an undo is spent on it, and a commit crossing the replica's word counts its
  operations though the replica dropped them: a round trip either way, and the
  counted edits are covered by `journaled-taken` once nothing else waits. An editor that detaches
  cancels its own tentative gestures and commits its undo groups. Gestures are named by the editor and an id of its own
  (`FromEditor::Gesture { id, .. }`, `FromEditor::Operate { gesture, .. }`), so one
  editor holds several.
  `be_sdk_type_guest::holds::Holds` decides, from the messages alone, which
  messages are held, so the host's replay and the replica's counts agree: a
  tentative gesture's begin, commit and cancel never count as local edits, and
  its operations count once the layer commits, in the order they arrived,
  before whatever ended it. The host keeps held messages in `replay` where they
  arrived, out of every cut and of what it keeps on the device, so a module
  restart rebuilds the layer and a crash loses it; at the layer's commit it moves
  the operations that count to the end of `replay` as ordinary ones, and drops
  the rest.
- **Peers preview held layers** (`replica/held.rs`). A replica tells its peers its
  layer as it grows (`SessionMessage::Held { layer, origin, from, to, operations,
  commits_through }`, at the same rate as presence: one per frame of a drag, the
  frame's edit alone): each edit held on top goes as an append (`from`, how many
  edits the peer holds already, `to` after), up to `APPENDS_BETWEEN_WHOLE` in a
  row; past that, and after any other change (a gesture of it cancelled or
  voided, a restart carrying it), the layer goes whole after the job, its edits
  absorbed (`from` zero), which a model document's absorb makes one write of each
  field that nothing else in it reads (a conditional set, an add, a removal that
  compares every field keep the earlier write). A participant joining is told it whole too, and so is one asking
  (`SessionMessage::HeldAgain`, sent once a layer by a peer that holds another
  count than an append starts from), once for each state of the layer however
  often it asks. A layer past `LARGEST_RELAYED_OPERATION` bytes or
  `LARGEST_PEER_LAYER` edits whole, absorbed, is not previewed, and a peer stops showing one past that or `LARGEST_PEER_LAYER`
  edits until its holder's next layer. Peer messages wait for a replica's load
  like everything it hears, so a late joiner shows what it was told as it
  joined. Its commit sends `commits_through`, the last local edit
  the layer goes out as; one that commits nothing, or a cancel, drops it (empty,
  with nothing to commit). Each layer has a number (`layer`): one about a newer
  layer replaces an older one not committing, while one committing stays beneath
  the newer until the order holds it (a second drag can start before the first's
  entry comes back), and one about an older layer is dropped. A peer drops a
  `Held` from a participant that may not edit, keeps each peer's layers
  (`peer_layers`, by client and layer number) and shows them
  above its own unconfirmed edits and beneath its own tentative layer, so each
  device sees its own drag on top. Peer layers count in `unsettled()`: a frame
  lands on editors as `Landed::On`, or `Under` its own layer; a local edit goes
  `Under` every layer, and another's entry `Beneath` them. The entry that brings
  the holder's origin to `commits_through` (`origins`) lands as `Beneath` with
  `local` no longer holding the layer, so no frame shows both or neither, and one
  the order passes over (below a barrier) takes the layer with it, as does a
  `commits_through` told after the order passed over those edits; a layer that
  leaves with no entry (a cancel, a holder leaving the session or
  losing edit access, a newer layer told whole) lands as `Landed::Relaid`, which
  only lays what is unsettled again (`EditorOperation { landed: Landed::Relaid, .. }`,
  with no edit of its own). A
  reload or replacement drops every peer layer, and the holder, reloaded too,
  tells its own whole again. Peer layers are never written, sealed, stashed,
  described or in `unheld()`/`content`, and touch no `History` or `Holds`: this
  replica's own edits record undo against what it shows without them
  (`own_visible`). A peer's edit to an item a layer moves goes beneath it, the
  layer showing what the commit will make it.
- **Arrival time.** The server stamps each entry with when it took it
  (`received`); an entry a device numbered offline has none. Content never
  holds an arrival: records that need the server's time are a signed log's
  entries (`LogItem::arrival`).
- **Sealing.** The lease holder commits at pauses: `QUIET_INTERVAL` (30 s) after the last edit, at
  most `COMMIT_INTERVAL` (5 min) after it started owing, once the order since the last seal passes
  `JOURNAL_BYTES` (1 MiB, an operation's part counted), at once when a stash is to be kept, and when
  it closes. It publishes `confirmed` on the head it last sealed, with the first stash in `keep` as
  a second parent; `publish`'s `journal` is what the journal starts from with it: the last sequence
  it holds, the session state as of it and the run of the order, which the host hands the server
  with the publish (`Write::seals_journal`), and keeps with the commit (`Commit::sealed_through`). A
  state past `LARGEST_RELAYED_OPERATION` goes by the part the replica puts it as first
  (`journal_state`; the seal waits for the put), which the base names (`BaseState::part`, and
  `journal-start.parts`, whose objects the server keeps while the base names them); a replica
  opening on the base reads it before it replays. The server trims its journal as the seal wins the
  head and tells every replica (`replica.sealed`), which takes it as its base once it applied that
  far, so a replica that takes the lease next seals on it even before the head reaches it as the
  block's (`head-moved`); the host trims this device's journal too. With nothing to commit, the host
  trims with no new commit. In a made-up session, what the server numbered and what the device did
  are sealed apart (`Boundary`). It goes on applying the order while the seal is out, but for a
  reload: that reads its commit, a wait of its own, so it and what follows wait for the seal
  (`passes_a_seal`). A rejected seal reconciles and seals once more; a head moved from elsewhere
  reconciles the holder, which merges what it holds into whatever it fast-forwards or merges onto (a
  fast-forward too: loaded as it is, the head would hold none of the identities the edits on their
  way name), stashes its side first when it holds entries no seal does: the server's by themselves,
  marked with the last sequence it holds (`stash_ordered`), and those only this device numbered on
  that (`stash_ours`). It publishes the result as a seal through what it applied, unmarked
  (`publish`'s `counts` is false: it holds a head no entry says). It takes the content once the
  merge landed, and every replica that hears of a seal it does not hold (`take_heard_seal`) reads
  its content under the session state it carries, so what the order numbers after the merge lands on
  those identities, edits not yet submitted included. What it hears of the order meanwhile waits
  (`awaits_heard_seal`). A merge the server cannot take is made again on its timer, on the newest
  head. A merge starts a new run, as a restart does, so of two seals the later run's, or in one run
  the later number's, holds all of the order the other does (projects/be3/decisions/a_merge_is_a_seal.md). A
  merge made offline over what the server numbered and what this device did starts the server's
  journal from the stash of the first (`publish`'s `numbered`). A fast-forward merges too, a pass
  over the content, unless nothing could name what the replica holds (no editor, nothing on its way,
  alone in the session). A replica made holder carries on from the last seal's head: nothing moves
  with the lease.
- **The lease.** The host hands the replica the session's membership
  (`replica.lease`, applying each membership entry as it hears it, and joining
  again on a gap), and the replica derives whether it holds the lease from it
  with the server's function (`Membership::holder`). It may lag the server's
  view by what is on its way, which at worst has two replicas seal at once, and
  the server's compare-and-swap takes one. There is nothing to renew, and a
  replica whose holder left holds it from that entry with no claim of its own.
  Each seal says its run of the order, so the server refuses a stale one, and the holder
  makes it again from what it hears. `claim` (a
  terminal host's) asks the server to write a claim, which takes the lease at
  once. A trim with no new commit (`rebase-journal`: the last one out restarting
  the session, a build of other formats starting the journal over) reaches the server only
  from the holder.
- **Opening.** A replica opens on the journal's base (`opening.journal`) and
  applies its entries, or, with `opening.sealed-head`, applies them on the commit
  the seal was made on and takes the seal as its head once it reached the seal's
  sequence. It reads the commits the journal's reloads name first
  (`journal_reload_commits`), and replays a restart and a replacement as applying
  them does. `replay` does the same outside a replica: for a reader outside the session, and for
  the base of a merge (projects/be3/decisions/a_merge_base_replays_the_shared_entries.md).
- **A journal that does not replay.** A replica opens on the commit, with the
  journal's edits lost, in three cases. The journal is of another tag
  (**Formats** below), or needs a commit that is gone (`openable`): the host
  hands it over with neither its entries nor its session state, at its last
  number (`opening.starts-over`), and `lost` when it had entries. Or the replica gives up
  a part the journal needs (its base's state, an operation's, a restart's
  state): it reads the parts the journal names first, again on a timer while
  reads fail, its editors showing it loading meanwhile, and gives one up after
  `JOURNAL_PART_TRIES` (about a minute). A journal already started over so says
  that itself (`Journal::lost`). The replica reports the edits lost
  (`status.undo.lost-edits`).
- **Starting over.** The holder of such an opening starts the journal over
  (`start_over`), under a new name (projects/be3/guides/blocks/client.md, "Runs"),
  and submits nothing until it hears the journal starts there, as the trim would
  drop it. It trims again on each head it publishes and on a timer
  (`start_over_retry`), as a trim may be refused or lost. One that gave a part up
  asks to be opened again before it starts the order over, as the part may read
  by then.
- **Formats.** A session and its journal carry the tag of the block's type (`type-info.tag`,
  `wire::session_tag`): a hash of the descriptors of its content, its operations, its session
  state (`LiveEdit::session_schema`; for a `Document` also the order of every kind's fields, as an
  edit names a field by its place in the source) and the journal's own entries. A build replays the journals
  of its own tag, whatever code wrote them, so an update that leaves those formats alone keeps
  every unsealed edit, the server's and a device's own; one that changes any of them loses the
  edits no seal holds yet, which projects/be3/guides/frozen_formats.md says the extent of
  (projects/be3/decisions/a_journal_is_tagged_by_its_formats.md). The descriptors name types and
  fields, so renaming one or moving its module is such a change too, though no byte differs.
  **A change of what an operation means needs a change of its format**: a new build that applies
  the same bytes otherwise replays a journal into something its author never saw, and no tag
  says so. Rename the variant, or add one. The same goes for what a descriptor cannot see: a
  field written by `#[schema(with = …)]` or a hand-written `Encode` describes only what it
  travels as, `Rich`, `Cells`, `Items` and `Sequence` among them, inside operations too.
- **Opening again.** A replica's `origin` is kept across its reopenings
  (`opening.origin`), and `opening.numbering` says what the edits it is given are
  numbered, so it numbers those it is given again as before.
  An edit whose number is no more than the most `through` of its origin the order
  holds was numbered already (the answer was lost to a disconnect or a module
  restart) and is counted, not made twice; an operation that begins with one is passed over
  by every replica (projects/be3/guides/blocks/host.md, "Opening again").
- **Restarts.** At a seal, once session state passes `RESTART_STATE_BYTES`
  (1 MiB) and the content's size, with no gesture or tentative layer open,
  while alone or past
  `RESTART_CEILING` times the limit, the holder submits a restart `Reload` of
  the seal, based at the seal's `through` and carrying the state at it, a
  barrier: every replica reloads the commit, carries the entries the order
  numbered after the seal from the commit with that state onto it, moves what
  it has not had numbered onto the result with `LiveEdit::carry_over` and
  submits it again, and undo stops there; journal replay does the same
  (projects/be3/decisions/a_restart_carries_what_was_numbered_after_its_seal.md,
  projects/be3/decisions/sessions_restart_when_their_state_outgrows_the_content.md). A
  replacement drops what was numbered after its base on purpose, and the holder
  stashes it; a restart must drop nothing.
  The last holder to leave rebases the journal with no state, so the next
  session starts fresh too. A test lowers the limit for a block it opens
  (`opening.restart-limit`, which be-block-type-host's tests set with
  `Replicas::restart_limits`), so its restart builds kilobytes of state; the
  guest's own tests lower it with `RESTART_LIMIT`, even mid-session. A host
  sends none.
- **Large operations.** An operation over `LARGEST_RELAYED_OPERATION` (1 MiB, a
  large paste) goes by the part it was put as (`Payload::Part`, put with the
  host's `part-writer` before it is submitted); what is typed after it waits in
  `unsent`. A replica reads the part with `read-part` before it applies the
  entry, holding the order behind the read, and reads the parts a journal names
  before it replays it. A read that fails is tried again after 1 s, doubling to a
  minute, for as long as it fails, since every replica applies the entry; a part
  longer than `LARGEST_PART` is passed over by every replica unread. A put that
  fails is tried again after 5 s, doubling to a minute (`Retry`, as for a seal or a merge
  that failed). No
  commit holds the part until the holder seals, so the server's hold on it
  lasts the whole upload grace. `replay`, for a reader outside the session,
  reads the parts the journal names (its base state's, an operation's) under
  its request, which the host serves only for parts sealed under that block's
  keys (`Scope::check`, which fetches a part this device lacks only as that
  block's, `Peer::is_part_of`). It reloads the commits it is handed: a reader hands none, so it reads
  a journal holding a reload as the head alone.
- **Replacements.** A whole-content replacement (`Replace`, `FromFile`) wins outright: the replica
  stashes what it shows, stashes the replacement on top and submits a barrier `Reload` of it, so the
  holder's next seal has the first as second parent and both stay in history. One numbered after a merge
  landed replaces what the merge brought in too; before, the merge that lacks it is refused and made
  again with it. What the order numbered past the replacement's base and before the barrier is
  in no stash (all but its maker's edits before `Submitted::first`, which the first stash holds):
  every replica remembers the content from just before the barrier, live or on replay (`dropped`),
  and whoever holds the lease by then stashes it and submits a `Keep`, trying again while that
  fails. Until the `Keep` is numbered the journal alone holds it, so the holder neither seals nor
  merges (`owes_dropped`). A replica with edits of its own the order never had stashes what it
  showed the same way: until its `Keep` is numbered the host keeps those, and what is typed next
  waits, as does the stash of what a second replacement dropped; a replacement asked for here
  meanwhile is refused. After a crash before that the replica opened next is given them again and
  makes them on the replacement: nothing is lost, but a restored version then holds them too. Every editor is sent a new snapshot. The change is answered once the server holds the reload, not when the order brings it
  back: a host that waits on the answer may be what would hand the replica the order.
- **Who sends what.** The server takes submissions and claims only from editors,
  submissions of the session's build alone. Relayed messages are presence,
  channel messages and held layers, which any participant sends (held layers
  only count from one that may edit); which head
  holds which number comes from the server (`replica.sealed`), never a peer.
  Editors are trusted with the block's content and session; only viewers are
  kept out. The server holds a part for the whole
  upload grace, far longer than a lagging replica needs; a replica may read only
  objects of blocks it may view, and opens them with that block's key.

## Announcements

An entry appended to a signed log can tell the block's members who are not
connected about itself once the server holds it, with what goes along with it
(`Along::announcement`, "Signed logs", above; chat's messages do):
`be_block_content::Announcement`'s text, the accounts it mentions, a `key`
naming what it announces, unique in the block and the same when the entry is
appended again, and `several`, the text for several sent together with
`{count}` for how many. Content edits announce nothing.

- The announcement waits in the outbox with its entry (`Peer::append`). Once
  the server takes the entry, the host keeps it durably, the text sealed under
  the block's key, in the refs database
  (`be-block-client/src/refs/announcements.rs`), whether a replica is open then
  or not. An entry the server refuses tells nobody: its announcement never reaches the refs. Forgetting a block, or
  losing access to it, forgets its announcements.
- `Peer::send_announcements` sends what is held, after an append the server
  took and at the end of each outbox drain; it sends nothing while one drains,
  so what a drain sends goes together. It marks each sent before it calls
  `notify`, putting them back only when the server cannot be reached, so a
  crash costs a notification rather than repeating one. `notify` names their
  keys, and the server pushes nothing for a call whose keys it has all told
  before: a device stopped after the server took the call but before it heard
  the answer sends it again on its next start, and the members hear it at most
  once. What waits together on one block is one notification: the text of one,
  or the newest's `several`, mentioning everyone they mention. The server
  allows `MAX_NOTIFICATIONS_PER_BLOCK` a minute per account and block, and one
  it refuses is dropped, never reported: it was about then.
- A key is announced once: one held or sent is not kept again (the host
  remembers the last 256 sent per block).

Tests: be-host-stack's `a_chat_message_*` (through `Peer::notify`, the
server's recipient selection and a Web Push service on loopback whose device
key is the P-256 generator, so a test opens each push and checks its text) and
chat's editor tests over be-sdk-test's store, which keeps announcements as a
simpler host: one device, every announced key remembered, with no cap.

## Editors are endpoints

A local editor follows the replica as a replica follows the order. The host
`attach`es an editor instance (with whether it may edit) and `detach`es it;
the editor's messages are `editor::FromEditor` (operations, gestures,
replace, presence) and the replica answers `editor::ToEditor` (a snapshot,
then operations and peers' presence). A replica drops edits from an
editor attached read-only, but counts them as it counts every operation an
editor sends. `attach` carries `acknowledged`, how many of the editor's
operations the content the replica opened on holds, and the replica sends the
editor nothing of the content until `resent`: the host calls it right after
`attach`, or, for an editor still open across a reopen or restart, after it
gave the replica again what it kept of the editor's edits, so the snapshot
counts them all in the editor's own count. Its bytes are the content encoded, but the first
editor of a replica that shows just what it opened on is sent the stored bytes it decoded:
content an older build wrote is in that build's form. The replica then lets go of them, as it does
a few seconds after it loaded (`STORED_FORM_KEPT`). The host's own editor (`HOST_EDITOR`)
is sent no snapshot and no edits. `all_resent` follows once every edit kept was
given, which for a replica that waits for its join is once that is answered: until then an edit
counts as made on the content the host names (`opening.kept-on`). A replica opened again in place of one that
already told an editor that same snapshot (its block's session joined once its creation was
sent) does not tell it again: the replica keeps the hash of the snapshot each editor holds,
until operations change what it shows, and carries it across the reopen, even when the
editor is attached editable where it was read-only: editability is not in the snapshot, and
the host tells an app editor that itself (`EditorContext::editable`, projects/be3/guides/blocks/apps.md). A `Resend` is always
answered. A reload other than a replacement may give what an editor's edits
name new identities (a restart does, and so may a reopening, `status.positions`): each snapshot carries how many the
replica took (`Snapshot::reloads`), the mirror answers a new count with
`FromEditor::Shown`, which must reach the replica, and an edit an editor sent
before it said so, made on what it showed before a reload, goes as what it
visibly did there (`LiveEdit::carry_over`): always after one that counts positions
anew, where the ids it names may be other text's, and otherwise only when it would do
nothing, as after a merge that wrote its line anew. `LiveEdit::follow` first brings what the editor showed up to what is visible, so that the
edit lands beside the text it was made beside, wherever that moved. An edit some of which names what
that content never held (`LiveEdit::holds`) is told as not sent, once an opening. An undo or redo
given again after a crash goes without: what it edited is not told as not sent. The replica keeps what the editors showed before each reload
one of them may still show. Detaching forgets the count. On the app protocol both directions travel
through the editor's `replica` resource (projects/be3/guides/blocks/apps.md, Content on the app protocol); `editor::EditorMirror` is the editor's side,
which `ContentProjection` is built on. Undo and redo are host `change`s, not
editor messages, since a shortcut may undo a block no editor shows.

## The library

`be_block_types![ChecklistContent { undo }, TextContent { undo, file }, ...]`
in a types crate defines `registrations()`, `block_types()` (the `Module`) and
`BlockTypes`, the guest. The crate exports it nowhere: a types crate is also a plain library
editors depend on, and two sets of guest exports in one wasm would clash. Its `:module`
(`type_module` in projects/be3/buck/wasm/defs.bzl) is a crate of one line, projects/be3/buck/wasm/type_module.rs, whose
`type_module!` exports `BlockTypes` over the library. Outside a release build that is the very
library the apps compile for wasm, so the types crate compiles once for both; a release build
links a copy at `s` (projects/be3/decisions/type_modules_link_their_library.md).

A plain-file form is `FileForm`. A types crate cannot implement it for
`Blob<Kind>` or `Document<Root>` (the orphan rule), so it implements
`BlobFile` on its blob kind or `DocumentFile` on its root and the library's
blanket impls do the rest. A type that takes any file (the workspace's)
sets `ANY_FILE` and is asked only after every other module
(`Modules::claim_requests`, which `be sync` and be-host's import share).

`Module`'s boundary turns each call into an input of the replica's state
machine and each of its effects (`effect.rs`) into an import call, so the
state machine never sees the protocol.

## Tests

`projects/be3/crates/be-sdk-type-guest/src/tests.rs` is where session behaviour is tested:
`Sim<C>` runs several devices, each with its own module and host connection,
delivers frames in order, keeps commits with compare-and-swap, runs a lease,
follows each editor with an `EditorMirror`, and moves time only through
`advance`. `quiet`, `crash` and `publish_elsewhere` inject the failures.
`Lone` is one module for looking at the calls it makes.

## Hosts

`projects/be3/crates/be-block-type-host` is the host half, natively on V8 (be-wasm-host)
and in process in tests:

- `modules`: the process-wide registry of what each type is (`kind_of`), and
  `Modules`, which routes each type to its module, starts and restarts each
  `Source` (in process, V8, or a web worker), and answers clocks and
  sleeps. A source that declares its types starts lazily, on the first call
  to it, so a host runs only the modules its blocks use; what a host must
  know without running one (names, icons, `plain_file`) comes from the
  manifest, and be-tool-cli's
  `a_manifest_says_which_of_its_types_have_a_plain_file` holds `plain_file`
  to the module's `type-info.plain`, which `be` and `be sync` read without
  manifests (projects/be3/decisions/plain_file_stays_in_the_manifest.md).
  `started(sources)` starts all, as `be` and `be sync` do. A
  module's types are taken only if its manifest declares them
  (`Source::declaring`).
- `replicas`: `Replicas<H: Host>`, the replica IO of
  projects/be3/guides/blocks/host.md (The peer and its registry) for any host.

be-host stages each app's type module beside the app, and `be` reads them as
be-host does, through be-host-staged (`be_host_stack::types::app_sources`):
from the apps staged beside it, or downloaded from its release by hash
(projects/be3/guides/apps/runtime.md, "Headless"), so no type module is compiled into it. V8
compiles each as it loads. Tests run every first-party types
crate in process with `be_type_bundle::sources()`.
