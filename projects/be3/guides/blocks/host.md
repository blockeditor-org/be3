# How the host holds content

Part of the block stack (projects/be3/guides/the_new_block_stack.md). The host is the peer,
not the app: an app never sees a key, the connection or the server. It is
handed content and graph answers and hands back operations and graph commands
(projects/be3/guides/blocks/apps.md). The code is `projects/be3/crates/be-host-stack`.

## The peer and its registry

The host's peer names no content type. Every type runs in a type module
(projects/be3/guides/type_modules.md): an app's own, named by its manifest's `block_types`,
staged beside the app as `NAME.wasm`, one instance per app; and the host's own types
(`be_sdk_type_host`'s `be_block_types!`: settings, repository, checkout), run
in process as its `BlockTypes`.

A type's name, icon, color, child edits and press come from the declaring
manifest (or `be_host_stack::apps::host_block_types`), held by the stack's apps
(be-host-stack's `apps.rs`, over the apps the root found, or be-host-staged for `be`), so a
type is known before its module starts; an app that declares a taken type or edits an
undeclared one is refused there, while be-host, which links no stack, takes every staged
manifest that parses. The
registry (`be_block_type_host::modules`, sources listed in
`be-host-stack/src/types.rs`) starts an app's module only once a block of its
types needs it, so `be_host_stack::kind_of` is `None` until then and the worker
asks `Modules::kind`, which starts the module. Merging, describing and
validating are requests to the module (`Replicas::merge`, by parts for a type
that merges by parts, projects/be3/guides/type_modules.md "Merging by parts"; `describe`). A block
whose type no module has has no content in the host (`be_host_stack::provided`).

## Blocks saved by another build

A block its replica could not read (`Status::unreadable`) is told to apps as `BlockInfo::unreadable`
while the replica is open, if it is damaged or gone for good, and be-sdk-shell shows a bar above it
(`UnreadableBar`) offering Delete. One a newer build saved, or not all of which was had yet, has its
editor's words alone, as has one that only damaged changes not sent yet close (`Peer::edits_damaged`,
or a head that waits to be sent): the person discards those among the unsent edits.
One that read but in part (`Status::misread`) is told of there too, and its bar offers nothing, as
the rest of it is used as ever.
The replica is opened again once the server tells another head (`Replicas::read_newer`), as another
version may save one that reads. One saved with another schema that still reads, as before a field
was added, opens as any other. Only content that was had and does not read
(`ClientError::misread`, `load-error.unreadable`), is locked, or is gone for good (`load-error.gone`)
is unreadable. Its editors show one sentence for it, the same in every app
(`be_block_content::unopened`), and the reason in full goes to the log.

`Status::misread` says why content does not read, wholly or in part: `Damaged`, or `Newer` when a
later version may have written it, as with a variant or a critical field this build does not know. A
part that does not read shows the field's default and is kept as it was through this build's saves: a
newer one takes no change here, and a damaged one is written over. A block the host holds itself (settings, input remaps) is reset
when it does not open for damage, with a notice, and never when it opens; one the server has yet to take too, as the blank is written here. One a newer build wrote is left as it is, as devices of other
builds share it, and a notice says that this device needs an update. Nor is one reset that is locked,
or gone for good (below), which for a local account is every block whose head this device lacks.

Opening a block makes none; it is made by the one creating it (`be_host_stack::create`). Editors of
one that is nowhere, or that this account may not view, say so in one sentence
(`be_block_content::NOWHERE`), and it is opened again once this device lists it as one to view
(`Replicas::take_openings_due`). Only one that is nowhere counts as gone (`Unopened::gone`), so that
what names it may have another made. That is the server's word, or a local account's own lookup: a
block the server refused to make is on this device among the unsent edits, so asking for it alone
fails with why (`Graph::refused`) rather than answering that there is none. Offline, a block this
device holds nothing of is said to open once back online (`be_block_content::NOT_HERE_YET`). At a
start it loads until the first attempt to connect ends (`Seen::connecting`), as that is work under way.

A load that fails otherwise answers `load-error.not-yet`, and the replica, if it had not loaded yet,
is opened again (`Replicas::not_yet`): once the block's head moves on, the connection comes back or
the account has the block back, and after a while where the failure passes by itself, as a busy
server's or a store's that cannot be read (`Replicas::load_retries`). A replica that loaded goes on
with what it holds, and its module tries again. So is one whose objects are not to be had now,
loaded or not: the commit is a head another device replaced, which the server drops at once (it
keeps no history the organization did not ask for, so a device that heard of a head can find it
gone), or the connection is down. It is opened again at once when what it loaded is no longer the
head, once the head moves on or its join answers when it loaded the head it knew while joining, and
once the connection comes back for a lost one. The same commit missing again after it opened is
unreadable, so the wait is bounded, and nothing is reset for it: gone for good once a join has
answered (`Replicas::gone`), and after a few openings while it still joins (`Replicas::retried`)
until that answer, which opens it again. A journal that rests on a commit that is gone, or names it,
is opened without its entries on the head, and the replica tells its edits were lost (`openable`). A
replica that waits stays unopened rather than loading: it runs its jobs on no content, as an
unreadable one does, so one asked to close closes.

The host keeps `be-objects/` and the refs database across builds.

## The worker and its replicas

`be-host-stack/src/worker.rs` is the peer's loop. `be_block_type_host::Replicas`
(shared with `be`; be-host's `Host` is `replicas.rs`, where reports land in
`Shared`) is the host half of every open block's replica: it joins the session,
reads the block's head (which lists it, so its followed tree tells it the heads other
connections publish), constructs the `replica` with the head, answers its calls
with the real primitives (`Peer::seal` then `publish_sealed`, `Peer::stash`,
resume, the lease, relays sealed with the block key, `sleep-until`) and keeps
what it reports (`report-status`, which carries the undo state too, `described`, `conflict`).
A replica that sends an editor a snapshot tells what describes the content a step later, or as it
closes.

A module runs on its own thread natively, in a web worker on the web
(`WebGuest`), and in process in unit tests (`InProcess`). A flush asks each for its seals and
goes on (`Replicas::keep_all_later`), answered once they are; a command that reads through a
module (history, a plain file, a version) waits for it in the loop, and the commands behind it with
it. A module that stops (a panic, or a step past `STEP_TIMEOUT`) is
restarted, unless it stopped `FAILURES_BEFORE_STOPPING` (9) times within a minute, when it stays stopped and
the host shows why as a notice (`Replicas::take_stopped_modules`; `be_lib_failure_budget`, which
the input remaps and Xwayland give up by too). A restarted module has its replicas reopened from their last heads with this device's
journal on them (Opening again, below), editors attached and messages since
the last seal replayed. `Replicas::forwarded` counts each attached editor's
operations per block, kept across reopens until it detaches and less any a
replica that ended never took; attaching an editor again tells the replica that
count less those about to be given again, and its snapshot waits for `resent`,
after them (projects/be3/guides/type_modules.md, Editors are endpoints). `native.rs` and `guest.rs` run the loop
over a `FileStore` (in a guest, the directory its spawner granted it).

Nothing in the worker runs on a timer: it waits on commands and the
connection's broadcast, with one deadline for the autosave a dirty session is
owed. `status().wakes` counts wakes, and a test asserts an idle peer never
wakes. The tasks beside the loop run only while it waits, so a pass whose wait was
over before it began yields once; a wait that fails reports how many such
passes came in a row.

### What the page reads: `Seen`

The worker's state is `Shared` (`worker.rs`); the part of it the host's synchronous calls in
`lib.rs` read (the graph mirror, open blocks' content, histories and descriptions, version
statuses, status counts, contacts, pairing, conflicts, search answers, editors' frames) is its
`seen: Seen` (`seen.rs`), and `Shared` derefs to it. The host never locks `Shared`: the
worker hands over a copy of `Seen` (`Handover`), which takes the place of one the host has not
taken yet, and the host reads the newest (`take_updates`). Neither side waits on the other
(projects/be3/decisions/the_web_page_never_waits.md). The large parts are `Part`s, an `Arc` the
copies share until the worker writes it. The maps in them are persistent and ordered
(`imbl::OrdMap`), and the graph's nodes are `Arc<Node>`, so that write copies the path to what
it changes, not the part, and telling whether two copies are equal skips every subtree they
still share, however large the graph is (the graph's
`a_head_change_copies_one_node_not_the_graph_a_seen_shares` and the stack's
`a_keystroke_copies_no_more_of_a_large_graph_than_of_a_small_one`). A write that would change nothing must not be made:
reaching a `Part` mutably copies it, so hot paths ask first (`Graph::reports`, `refers`,
`derives`, `wanted`) and write only on a change.

What the worker is doing (`Seen::progress`) and how much is left to save move several times a
letter typed, and what else the host shows once, so each copy says how far it moved from the
last (`seen::Moved`): progress wakes the host only while drive waits on it or the stack is
hurried, and the stack's instance counts all it is watched for (`instance::Stack::step`) only
when something it shows moved, it was called, or something woke it. A new field that says how
much is left to do belongs in `Seen::moved_from`'s counts.

The worker publishes at the end of each pass and before the host hears anything from it:
change notices (`changes::post`), the answers to the host's replies (`seen::hold_answer`,
a flush's too) and the notices shown to the person (`seen::notice`) are held in the handover (`Handover::told`) and go in the next update that hands
over the worker's `Seen`, whoever makes it: the one a task publishes once the worker yields,
which then wakes the host, an edit the worker makes itself (`here_mut`), or a test's
(`wait_until`, `with_shared_mut`), so the page never reads what the worker did without
hearing of it. The host takes the updates once a frame, as be-host's
frame starts (`take_updates_in_frame` in `frame.rs`), so every read in a frame, be-host's and
the app runtimes', reads one snapshot; then its watchers hear the changes and the replies'
callbacks run with their answers, reading what the worker did before answering. An editor's
frames are messages to it, not state: they go as soon as they are handed over, not at the
next frame (`take_editor_frames` decodes what came since into `Stack::fetched`, which the next
take applies). So within a frame an editor can hold a frame whose effects (a new child, a
moved head) its host's reads don't show until the next frame's take: frames and reads agree
only from the next frame. Answers that land after the stack stopped are lost with it. A test that runs
no frames has a thread take each update as it lands under `testing` (`start`), until a frame takes them;
that thread tells the watchers only after it applied the update, so a test that steps an editor
takes the updates as each step starts (`take_updates_in_frame`). In a
guest (the root's stack instance) a task takes each update as it is handed over, since no frame
does. What must block on the worker natively (a flush as a host closes) takes updates as it
waits (`wait_for_answer`). `wait_until`, and a
test's change to `Shared`, publish and take too.

What the host changes itself is an `Edit` (`create`, `define`, `set_parent`, `want`, an
import, revision previews, comparing conflicts, taking an editor's frames): applied at once
to the host's own view and sent as `Command::Edit`, numbered, which the worker applies as
it takes the command, in the order numbered (`edit` numbers and sends under one lock). Until
a `Seen` says the worker applied it (`edits_applied`), the host lays it over each `Seen` it
takes, quietly (`changes::quietly`): the host heard of it when it made it.
Everything else the host asks for is a command;
`Seen::done` against the commands sent is what is pending. A command's reply (`replies::Reply`)
holds what its answer calls back (`replies::expect`): the worker answers it in an update, and one
it drops unanswered, or that the stack stopped before, calls back nothing.
With no stack running, a command with a reply is answered at once with its refusal
(`replies::Refusal`: "Open an organization first." for a `Result`), so nothing waits on a stack
that is not there. What only the worker's `Peer`
can say is worked out into `Seen` too: offline, which blocks are out of reach
(`Seen::out_of_reach`, worked out again only for the nodes that moved and the blocks the worker let go of, `Shared::refresh_reach`), so the host holds neither
the `Peer` nor the connection; stopping closes the worker's (`worker::cut_off`). The modules' held clock and the offline choices
(`offline_choice`) are handed to a stack as it starts (`worker::Start`), then as
`Command::HoldClock` and `Command::OfflineChoices`. The page reads which block types the
worker's modules know from `Seen::kinds` (`be_host_stack::is_known`, `kind_of`), never from
be-block-type-host's registry, which only the worker reads; what the worker shows through
be-host-base's notices goes in an update too (`seen::notice`), as answers do.

The reader and the worker share one process's channels and one `Handover`: natively the worker
is a thread, in a guest a task on its executor. be-host links no stack: it reaches the one its
root's instance runs, and finds its staged apps through be-host-staged.

Tests wait on the stack with `be_host_stack::wait_until(what, read)`, which
fails at the caller, naming `what` ("opened the note"), after `WAIT_LIMIT`
without the stack saying anything (or `WAIT_CAP` in all) instead of waiting forever: tests share one stack in turn, so one endless
wait would hang the whole target. A busy machine slows the stack without
silencing it, so the limit counts silence, not time. A stack on a driven
clock (`Clock::driven`, which be-host-testing's harness uses) also has its
waits move the clock on to the stack's next reconnect, and all the stack's
time with it, so a failed connect never strands on a clock nobody moves. A
test that moves its clock itself uses `Clock::manual`, which no wait moves.
A test whose stack frames take (`take_updates_in_frame`) and that waits on a reply's callback (a served command's
answer, which `wait_until` does not see as progress) steps with
`take_updates_or_wait(what, done)`: it takes the updates and, unless `done`
holds, waits for the worker's next hand-over and takes that.
Commit times and an embedded server's history follow `be_block_commit::now_milliseconds`, which a
test pins with `pin_now` to step history a minute at a time (be-host pins it to
its wall clock while that is pinned, so `drive pause` moves it).

The host refuses an `Operate`, a `write-content` and graph commands
for a block the account may only read (be-host-blocks' `editable` asks
`be_host_stack::access`); it does not rely on the app's `editable()`.
`be_host_stack::access` is the one answer to whether a block's content may be
edited now: the mirror's access, but at most `View` while the block is marked
(`Seen::marked`, below, "discarded"). Editors are attached with it and an app
is told it, as it opens and when it changes (`EditorContext::editable`).

## Connections

`accounts.rs` is the account client: it connects to `{server}/api/be`
(be-server accepts any path; the suffix matters only behind a routing proxy),
registers, signs in and out, lists and creates organizations, and handles
invites. `link.rs` holds one connection per signed-in account and server until
it closes; sign-in hands it over (`link::adopt`) and others borrow it
(`link::signed_in`), reconnecting only once it closed. A connection keeps the
clock it was opened on, so a worker on a test's `Clock::manual()` opens its
own.

The server keeps one open organization per connection, so only the worker
opens one, after the last worker stopped (`Link::open_organization`). Opening
it again drops the connection's listings, so anything needing the
open organization's escrow key (inviting, creating an agent) goes through the
worker's `Peer`. A stopping stack closes its connection: natively `stop` closes it at
once, before anything borrows it again, and the account's reads (`accounts::read_signed_in`)
are asked once more on a new connection when the one they used closed under them.

The refs database is one per device, `be-refs.sqlite3` beside `be-objects/`
(`be_host_stack::refs_in`, `/be-host` on the web). The worker builds its `Peer`
once per workspace, with `Peer::cached` when the database has a session for
that server, account and workspace (so the graph and open blocks come up with
no network), and hands every later connection to it with `attach`.

## Disconnects, offline and stopping

`flush()` waits until the server ordered every edit an open replica in a live
session submitted (`Replicas::ordering`), and until a block sent edits while it
opens has opened with them, seals, and waits until every open block is kept: in
the server's journal, this device's, or a local commit. It
waits for the server no longer than `FLUSH_TIMEOUT`, so closing a host whose
server stopped answering does not hang; what that server never ordered is
still kept on the device (Opening again, below). The page measures that limit
on the stack's clock (`Config::clock`, `wait_for_answer`), so on a test's
manual or driven clock it passes only as the test moves the clock: a test that
flushes or stops while its server is silent runs that on a thread of its own
and moves the clock past the limit once the wait began (`tests::wait_out`,
which reads the moment from `Shared::answer_waits`). `stop()` flushes first,
so organization changes do too, because closing the connection would lose an
edit on its way; `crash` does not. What a flush kept is sent as the outbox
drains. A version snapshot, which seals the open blocks first, waits the same way in the worker
(`after_order`), and until the modules took every edit sent before them and no change waits for its
block to close; then it passes the same
waits as every other command (`admit`: for its uploads, then its turn
behind the server lane). One released from those waits while edits are again
unordered goes back to `after_order`, since its seal must come after them. A
change of a block whose replica is on its way out (closed while the server has
yet to order what it was sent) waits too (`Wanted::after_closing`): it is made
once that replica went, by one opened in its place, and holds up no other
command.

A dropped connection (`Connection::closed`, not the broadcast, which outlives
the socket) leaves content on screen; the worker backs off (`retry_delay`: seconds, but minutes
where the server is of another build, `Seen::other_build`: it is otherwise offline like any other
(`ClientError::is_unreachable`), and the root says so in a notice, with how to update where the server is the build's own,
cut short by `retry_now`, which the host calls as the app comes back to the
foreground, takes the focus or finds the network changed; a root that reaches
the stack through its instance relays these, with going to the background and a
hurried frame, as `be3:stack`'s `lifecycle`, from its host's `lifecycle`,
be-sdk-root's `stack::relay_lifecycle`, which tells it of the background again once what the apps
held back reached it), reconnects, reloads the graph and rejoins every open
block. Meanwhile it keeps serving from the same `Peer` (the loop's `Line`:
`Up` or `Down`), and every open replica is handed a made-up session whose lease
it holds (`Replicas::disconnected`), in which this device numbers what it
submits, and each is asked to seal at once, locally, since reconnecting reopens
it on the server's journal. `Replicas::reconnect` asks the same of every replica that holds
unsealed work (one opened offline that replayed this device's journal, one
opened as the outbox drained), and a join's answer waits (`Replicas::settling`) while a seal of the replica is asked, on its way,
or answered and not yet reported, since its head is moving past the reported
one, and while a submission of it is unanswered (`Open::submitting`): one answered as held that
is neither in the journal the join answered nor heard since has the replica join again, or its edit
would be given again and numbered twice (`Open::held_joining`); and
when, after a seal was asked of it (by `reconnect` as the join began, or once
by the join itself), the order holds journaled edits no seal holds and no seal
would take them (`rejoin_held`: a restart of its own is on its way, its seal
failed and backs off, or a merge cannot read its parts), until a status says
one would. A block closed or reopened
meanwhile lets go of that join instead (`Replicas::let_go_if_held`): its
replica ends in its made-up session, sealing there as it closes, and one
reopened opens afresh. A seal in a made-up session goes to the outbox without
merging (`merge_diverged` merges it after a drain), and a made-up session speaks
the replica's own formats, so a replica's journaled edits reach a commit before it
joins a session of other formats and diverges
(projects/be3/decisions/journaled_edits_reach_the_outbox_before_a_join.md). What the
order numbered while the join was on its way reaches the replica it opens
before its edits are given again, so one the order took meanwhile is not
submitted twice: the join's journal may predate it, and each opening numbers
its submissions from a fresh counter. A replacement of the content
(`change.replace`, a file put over it) is an edit too, which the replica makes by a stash and a
reload, in a made-up session as in the server's. In the server's it is sent only once the order
goes on from what it was made on (`Replica::head_beside`): made on a commit this device's drain is
still to merge, it would bring that in a second time. Made on a later head than the order goes on
from, it holds that for everyone in the order (`replicas::Order::replaced`). Until a replacement lands,
the replica's status is not clean (`replacing_from`). `Connection::is_closed` reads true as soon as `close` is called, a moment
before `Connection::closed` says so, so be-host's link never hands a new stack
the connection a stopping stack closed.

- **Opening again.** A replica opened again (on joining, rejoining, a module
  restart, or when the host fell behind what the server sent) starts where
  `journal_for` says: on the server's journal, at its base, when there is one
  (the order goes on from there; the host then tells it of heads that landed
  since, and its holder merges them in), or on the head when it is a seal made
  on that base that the journal reaches (`opening.sealed-head`). Nothing looks
  further down the head's seals: every seal of the server's order made on the
  journal's base trims it as it, or a merge over it, wins the head
  (projects/be3/guides/blocks/client.md, "The journal"), so above the base are only seals
  made offline, which count the device's own order and are merged in;
  offline, on this device's journal when
  it is on the head, entries included, `journal-kept` when this device numbered
  them. This device's journal keeps the server's as joining answered it. A
  server with no journal of the block starts one at its head: online, this
  device's journal is passed over then, unless it holds what only this device
  numbered, and a replica joining as the lease holder first starts the server's
  journal from this device's when that is on the server's head
  (`started_from_mirror`), so the session state its last seal kept, which an
  editor shown that content numbers its next edit by, goes on. The
  replica is given again the local edits its module took that neither the head
  nor the order holds (`Open::replay`), with the messages tentative gestures
  hold where they arrived, which no cut or keeping on the device takes
  (projects/be3/guides/type_modules.md, Tentative gestures): every status cuts `replay` at
  `status.sealed-taken` (what its head holds, a replacement on its way not
  included), and a reopen at `status.journaled-taken` too. The replica keeps its
  `origin` (`Open::origin`) and is told how the edits it is given are numbered
  (`Open::numbering`, `opening.numbering`), so it numbers what it is given
  again as before and skips what the order holds already: an edit whose answer
  was lost is never made twice. The same holds across a stop or crash: the host
  keeps each open block's origin, its numbering, the last edit the server may
  hold (`Open::submitted_through`), the editors' frames in `replay` and what
  those carried over a restart became (`Open::carried`) (`refs::OpenEdits`,
  sealed, kept as they change by `Replicas::keep_edits`), and a replica opened
  later is given them under that origin.

  What is kept is written within two seconds ("Edits reach the disk in groups"
  below), so a crash may take edits the server's order holds already. Hence
  runs (`be_block_session::Numbering`): a block opened from what the device
  kept numbers what is typed next in a run of its own, above any number the
  process before it can have used, so the order never takes it for one it holds. The run is written
  before the first edit of it goes anywhere, and so is that the server may hold edits
  made offline, before those go (`Open::owes_keep`); a write that fails fails the
  submission, which its replica sends again (`Submitted::NotTaken`), except for a block's key
  not on the device yet, when the submission waits and is written ahead when it
  goes again. Nothing else waits for the disk to be sent.

  An operation says the first and the last local edit it holds (`first`,
  `through`). Edits given again after a crash go as new operations, and the
  first copy may still reach the server, late, from the connection of the
  process that crashed: every replica passes over whole an operation whose
  `first` is at or below what the order holds of its origin
  (`Replica::holds_already`). It keeps its number in the order, and counts
  nothing in its origin's `through`; its sender, if some of its edits are not in
  the order, sends those again. The host's
  `each_edit_counts_once_wherever_a_network_or_a_process_stops` runs seeded
  crashes, before and after such writes.

  A replica that carries its edits over a restart of the order (`carry_pending`,
  each carried edit keeping the `through` it had) has the host keep what each
  became (`host.keep-carried`, `Replica::keep_carried`, after reporting the
  positions they are on, which the host takes as it would from a status): one
  given again as typed was made on content the restart replaced, so it would
  apply nowhere. A replica opened again is given those with the edits
  (`opening.carried`) and submits them in their place. A carried edit too large
  to go inline is kept holding its bytes inline all the same, and goes as the
  part they are put as.

  The ids an edit names text by are counted from the commit its replica loaded afresh, and anew
  at each restart: `status.positions` says which (`be_block_session::Positions`), the host
  keeps it with the edits (`Open::positions`, `OpenEdits::positions`), and every opening in place
  of another, or given edits a stop left, is told it (`opening.kept-on`). A replica whose
  content counts from elsewhere (one opened early, on the commit this device holds, whose join is
  answered with a journal; one whose order restarted while the device was away) carries each edit
  over from the content it was made on (`Replica::carry_given`), handed to it by the replica
  before it, or read from that commit after a stop: given as typed, it would land in other text.
  The host keeps what each became, as over a restart. An edit that names what that content does
  not hold (made in text of an order that is gone) is told to its editor as not sent.
  A reload names as its `through` only what the order holds already
  (`Replica::entry_through`), never edits still unsent, which a replica opened
  again would take as ordered. The stash of edits a replacement from elsewhere dropped unsent
  names those (`Dropped::own`): they are gone and must not be sent onto the content that replaced
  them. Until it is numbered nothing made after them is submitted, which would name them too.

  Kept edits that do not open while the block's own key is not on the
  device stay as they are, and the block waits locked until keys arrive
  (`Replicas::lock`), so no replica writes over them. Whether the block's key
  is here is asked read only (`Peer::holds_key`); offline that cannot be told,
  and the block is neither locked nor opened until the host reconnects. Ones that do not open
  otherwise (unreadable, or under a key that has not come though the block's
  has, such as a key generation that has not arrived yet: those are set aside,
  not waited for) are set aside (`refs::SetAside`, never sent) with an error
  naming how many, and the block opens under a fresh origin. Once keys arrive,
  set-aside edits that read are told so, and that they were not sent
  (`Replicas::read_set_aside`), and left a tombstone (their count). A block
  keeps its newest `SetAside::KEPT`, and forgetting the block drops them; a
  block whose kept edits hold any is not forgotten, until this account lost
  access to it and its unsent edits are discarded (`Peer::discard_unsent`,
  which in the same step drops its kept edits, its journal and the commits it
  sealed still in the outbox, and puts its local head back on the server's;
  the unsent list shows how many kept edits it holds,
  `UnsentBlock::kept_edits`). The list has the blocks with log entries that were
  not sent too (`UnsentBlock::entries`): their app sends them again while the
  account may write there, restoring does not, and discarding lets go of them. A company's
  Delete setting discards them too, its grace after, once the account may not read the block
  (`Peer::expire_unsent`). Its open replica closes
  (`Replicas::stop_keeping`), and one opened next starts under a fresh origin.
  Until the discard no replica that joined shows the edits set aside, though the
  local head stays on them: one that lost edit access follows the server's
  order, and a session of viewers has no holder to merge them in, so they show
  only among the unsent edits and as not sent to its editors
  (projects/be3/guides/blocks/apps.md, "Sending"). What it takes meanwhile (an editor
  attached before the access changed, or the host's own edits) the server
  refuses (`PermissionDenied`), as it does what is typed before this device hears
  of the lost access: the host numbers it in this device's own order instead, as
  what is typed offline (`Replicas::submit_here`), so its replica seals it in a
  made-up session, the drain sets that seal aside with the others, and the
  replica joins again on the server's order. A host that sends no outbox (a `be`
  session, as `be terminal-host` has) lets go of the replica instead
  (`Replicas::joins_once_sent`): its session ends, and it connects again. Until that seal, which waits for the
  block's key of now, the edit is kept on this device (`Peer::keep_open_edits`)
  under the newest key it holds of the block, so a crash does not lose it.
  The discard marks the block (`refs::Dropped`), until a join's `may-edit`
  says this account may edit it again (`Peer::join_session`): a listing that
  says so may be older than the access that lost it, so it does not count,
  and forgetting the block keeps the mark, as its replica may still be open.
  While marked, its editors attach read-only (`Open::marked`, refreshed as
  each join answers), so nothing is typed that would be lost unseen. The
  replicas tell the worker as a replica opens and once the replica a join
  opens has its editors attached as the join says (`Host::set_marked`), and
  the discard tells it too, and the stack seeds it from the refs database's
  marks as it attaches its peer, so a restart keeps it before any replica
  opens; the page reads it as `Seen::marked`, which caps
  `be_host_stack::access` at `View` and so caps graph commands
  (be-host-blocks' `editable`) as well as editors, so app editors are told they are
  read-only and then editable again (a test of the stack waits for `access`
  rather than for a snapshot, which a reopened replica does not send again); keeping
  its edits fails (`ClientError::Discarded`), so a submission waits rather
  than going out unkept; a seal answers unchanged
  and its commit never reaches the outbox (`Refs::push_publish`, checked as
  the discard checks), so what the closing replica held is sealed into
  none; and a commit sealed before the discard that the server refuses after
  it is dropped rather than set aside again (`Refs::move_to_unsent`). Nothing
  typed after the account lost access reaches the server once it may edit
  again. Opened before it
  joins (offline, or joining), or as its session ends, it numbers here those the server may hold
  already as well (`Submitted::unanswered`), so nothing is refused or left out because an answer
  never came. It seals first what the server numbered (`Boundary`), which counts in the server's
  order (`SealedThrough::offline` false, projects/be3/guides/blocks/client.md), then each of
  those by itself, and the commit says whose edits it holds (`Commit::unanswered`): a merge with a
  side whose order took one counts it once. An entry the server numbers while the replica is on a
  commit of this device's that still waits is sealed so too, as the order lacks that commit
  (`Replica::head_kept`). The join opens on the server's journal reaching
  that seal, whether it is still in the outbox or a drain published it after
  the server answered (be-host-stack's
  `a_seal_made_while_a_join_holding_kept_edits_is_held_lands_each_edit_once`,
  holding the join with `pause_rejoin`). Once joined, the order says which it holds, even after
  a seal trimmed the entries that held them: the journal's base and each reload
  carry each recent origin's highest `through` (`wire::BaseState`, sealed with
  the rest of the base).
- **A lost entry.** The host tracks the last number of the order it heard per
  open block (`Open::heard_through`); an entry past the next makes the replica
  rejoin and open again on the server's journal. An entry counts as heard, and
  goes into this device's journal, only once it opens and is handed on: one that
  waits for its key (Locked messages, below) is told again once the key arrives,
  and counted already it would be passed over then, leaving a gap in the order
  that holds back every entry after it, the replica's own edits included ("1
  submitted, not yet numbered" for good). One that cannot open is recorded and
  left unheard, so the next entry finds it lost.
- **Opening early.** A block this device knows opens from its local head in a
  session a placeholder holds (`JOINING_OWNER`) if joining takes longer
  than `EARLY_OPEN`; when the join lands (`Io::Joined`) the replica is reopened
  with the real session, replaying what happened meanwhile; an editor that made
  an edit kept for that and has detached since is attached for its edits to be
  given again (`Open::departed`), or the replica would drop them. A seal asked of a
  joining replica with unconfirmed edits first gives it a made-up session whose
  lease it holds, so flush and stop never wait for a join.
- **Opening offline.** A block opened while down gets a client of its own,
  made for that open with the top bit set (`unjoined_client`: never the sequence
  library's `LOADED`, whose edits `Sequence::replace` refuses, and never another
  device's), holding the lease of a made-up session (`Open::made_up`): `Submit` is numbered in this
  device's own order (`Peer::submit` offline) and heard by the replica at once,
  `Publish` becomes `Peer::seal` (a local commit in the outbox), `Resume` treats
  the local head as remote, and claims, trims of the server's journal and relays are skipped. It opens on the newest head whose content the device holds
  (`Peer::held_head`, projects/be3/guides/blocks/client.md), not the server's newest, which
  it may never have read. The same happens while the block
  has outbox commits, and while the host keeps (`Replicas::keep_all`, used by
  flush and stop). Online, `Resume` reconciles with `Peer::newest_head`: the
  local head while the block has outbox commits (a definition the worker wrote
  beside an open replica), so the replica seals on top of them, not beside them
  where the server would refuse one side. An operation the
  server never answered is numbered here as any other, marked as one its order may hold too
  (`Submitted::unanswered`, "Opening again" above), and lands once either way
  (`an_edit_whose_answer_a_lost_connection_took_after_a_seal_counts_once`). One that never went,
  carried over a restart (`host.keep-carried`) or failed before it was sent, is not marked.
  `Replicas::submit` says for each answer who sends the edits next.
- **Draining on connect.** The worker drains the outbox in a task
  (`Tasks::sync`), merges each `Diverged` block (`Replicas::merge_diverged`:
  `Peer::reconcile`, then the module's three-way merge, published with the
  local commit as an extra parent, and an open replica moved to it as to any
  head this device wrote, `moved_here`), and only then rejoins open blocks. It
  drains again after restoring unsent edits, after keeping, and every
  `OUTBOX_RETRY` while something waits. A drain that kept a change it failed
  to send, or that the server refused for now (`Drained::Failed`, `Refused`),
  drains again on what may let it through (`Tasks::drain_missed`): keys
  changing, a lane command ending (a revoke and its rotation), an open block's
  key changing; one that comes while a drain is under way drains once more if
  that drain missed (`Outbox::signalled`). After a revoke, a drain running
  beside the lane's rotation can meet the old epoch shown outdated before the
  new one exists (not reproduced: no test makes a drain fail this way), and the
  timer alone would hold the edit 30 s. This retry on events was chosen over
  gating a block's drain while a lane command rotates its key: such a gate must
  cover the rotation alone, since a lane command first waits for the drain to
  send what it needs of its block (`Tasks::sent`), and a gate over the whole
  command would leave it waiting on itself.
- **Session calls off the loop.** Relays, claims, leaves, unwatches
  and resynchronizing joins are answered in tasks (`Io::*`). They are written
  the moment they are made, so a leave and the next join reach the server in
  order; an answer older than the replica's session is dropped.
- **Locked messages.** A relayed message or an entry of the order is unsealed on the spot; one whose key
  is missing (`ClientError::Locked`) waits, with that block's later events
  behind it, for one search per key (`Replicas::searching`), started by the
  first such message whatever else searches for the key (`Peer::learn` may
  answer only after it arrived). Once a search for its key has answered
  (`searched`, cleared when a search opens keys and on reconnecting), a message
  still locked is dropped and recorded, so a peer sealing with a key this device
  cannot get costs one search.
- **An edit refused for a missing key** (`Refused`) waits for it and goes once keys arrive
  (`Replicas::unlock`). Every change of keys leaves others' edits waiting for a moment, so the person
  is told only after `KEY_LATE`, while connected (`Replicas::keys_late`): once, and in the menu until
  the block's edits went (`Kept::Keyless`). A replica that joins or opens again gives them
  again, and the wait starts anew. A relayed message that waits so (`HeldRelay`) is said
  nowhere.
- **A module that restarts** has its replicas opened again on this device's
  journal and, in a live session, joined again before it is given their edits
  (`Replicas::restart`), so the replica opens on the server's journal: this
  device's copy was never trimmed by another device's seals, and an edit on its
  way when the module stopped is found in the order rather than made again.
  Edits its editors make and changes the host asks while it rejoins are kept
  with the others and reach the module only with them (`Open::withheld`):
  given one sooner, the replica would submit it, and the opening on the
  server's journal would take it twice. A change's answer waits until the
  change is given. A rejoin that fails, or the device going offline, gives
  them then, as an offline restart does.
- **A join that fails while connected** (`Replicas::join_failed`) is made
  again when the replica asks, after 5 s doubling to 60 s, as no reconnect
  comes to make it. One refused because this account lost the block goes on in
  a made-up session and is made again once this device hears that the account
  may view it (`created`), and one that lacks a key once keys arrive
  (`unlocked`). A block this device holds nothing of has no replica to ask:
  the worker opens it again on the same waits (`Replicas::take_openings_due`),
  its editors loading meanwhile, and told why from the third failure on, or
  at once while offline (`ToEditor::Failed`, which the snapshot clears once it
  opens). One this account may not view is opened again once it may.
- **After a kill**: an app that is killed leaves edits in the journal and in no
  commit: a folder's head lacks its new block, and nothing sends the edit. At
  its start the stack opens each such block (`Session::open_unsealed`), one a
  pass of its loop, after whatever else there is to do, seals it and closes it
  (`close_sealed`), offline too. Until then its new children are not placed yet
  rather than deleted, here and on other devices (projects/be3/guides/blocks/server.md, "Liveness
  and reclamation"). One that does not open keeps its edits and is tried again
  as its key arrives, as the connection comes back and at the next start.
- **Stopping**: `be_host_stack::stop`, `stop_and_wait`. The connection closes at once
  (`worker::cut_off`), so what the server was asked fails. The worker takes in every command sent
  before, goes offline for good (`Session::leave_the_server`) and carries out what still waits its
  turn (`Session::waits`), in order, before it keeps the open blocks: nothing a person did is lost,
  nor waits for the server. A command under way in the lane fails or finishes. What only the server
  can do is refused, and a notice says so (`not_done`), as nobody hears the reply; so is a version
  that waits for the server to order an edit, which no seal here would hold. A notice told
  once the page takes no more updates is shown past the handover (`Handover::put`). Tests stop as a
  crash would with `crash`: the worker ends without keeping the open blocks. The refs database
  stays open in the process, so what waited to be written survives there; a test that must lose it
  opens the file again (be-block-type-host's `fleet`).

What the person is told of what fails (worker.rs) goes one of three ways, in words with no id:

- What they did that was refused or not done is a notice, once (`refused`, `not_made_for`, with the
  reason of `crate::why`): a move, a name, a new block, a copy, what a seal holds. So is what became
  of edits that could not be read (`Host::tell`).
- What this device keeps and cannot send, or not yet, is a state (`Seen::sync_error`,
  `Status::sync_state`), which the menu shows until nothing waits any more. What is kept back of a
  block (`Shared::kept_back`, `keep_back`), for each reason there is (`Kept`), is a notice as well
  when it is first found, and none each time after.
- What no person caused (a search index, a module, a read that failed) is `Seen::error`, which only
  the block stack panel shows.

A move changes what both containers list before the server is asked for the block's new place, so a
refused one, or one discarded among the unsent, has the worker list the block where it was again
(`moved_back`, `Outbox::put_back`), and tell the person where a container does not take that. That is
in memory alone: a crash before a container's edit is kept leaves both lists as the move made them,
and so does a move that is itself damaged on the device and discarded, or one set aside that a
company's Delete setting discards (`expire_unsent`).

`be_host_stack::status()` reports `connected`, `syncing`, `waiting` (outbox
operations), `unsent`, `conflicts`/`conflicted`, `kept`, `connecting` and
`unsaved` (blocks with edits not on this device's disk: `Replicas::counts`' third
number, neither in a journal nor in its kept edits, and those kept and yet to be written,
`Replicas::unwritten`; plus every command sent and not yet carried out
that may change what the person made, not a held clock, a flush or a seal
(`Command::changes_nothing`), and imports; an edit the
server does not hold yet, or no commit, is not counted, and nothing settled
waits on a server that does not answer). The "Saving changes" toast follows `unsaved`.

A flush (`send_flush`) is answered with the worker's count of what ending the process then would
lose: open blocks whose edits the journal does not hold, blocks still opening that were sent edits,
commands sent before the flush that still wait in `Uploads` or `Served`, and unfinished imports.
Commands sent after the flush do not count. `stop_and_tell` reads it: with nothing left, once the
outbox has drained, the server has it all. `flush()` only waits for the answer.

Not built yet: a closing web tab cannot wait for `flush()`, so it asks first
(`beforeunload`) while anything is unsaved.

**Edits reach the disk in groups**
(projects/be3/decisions/edits_reach_the_disk_in_groups.md). A write to the refs
database of rows that may wait (`refs::Table::waits`: local edits, journals, and
what the device remembers of the server) goes into a map in memory, which every
read of the database sees. A task beside the worker's loop (`write_as_due`)
writes the map in one commit two seconds (`WRITTEN_AFTER`) after its first row,
and is not woken while it is empty: the loop itself may wait long for a server
gone silent. A row that may not wait (a seal, a key, a creation, the outbox) is
written at once, and the map with it, so the disk always holds a state the
device was in. A flush and a stop write it before the worker is asked anything
(`send_flush`), so no server is waited for, and again once the worker has kept the
last edits. `Peer::write_waiting` asks for the write; nothing else chooses.

Every way the app ends comes to one of the two:
- the background (Android's `onStop`, a covered window, a hidden page): `Lifecycle::Background`,
  a flush;
- closing the window, logging out of a login session, SIGTERM, SIGHUP, Ctrl-C and the end of a
  Windows session: `Root::ask_close`, which tells the stack `Background` and waits until nothing is
  unsaved;
- anything else that ends the window (the display server went, a panic in a frame): be-host has
  the root leave as for the background first (`RootShell::exiting`);
- signing out, another account or organization: `be_host_stack::stop`;
- a closed browser tab: it asks first, as nothing can be waited for there.

What none reaches loses what the map held, at most two seconds of it, less what the server
already has: a process killed, a power cut, a computer that sleeps and never wakes, and the
instance of the stack or the root stopping on a trap or crashed from Running Apps, whose memory
goes with it.

A commit that fails leaves the rows in the map. They are tried again every two
seconds, the sync state shows why, and the edits count as unsaved until it
succeeds. Edits still go to the server meanwhile, except the first of a block just
opened from the disk and those made offline before. Nothing bounds the map but
the person, who is told: it holds the last value of each row, so it grows with
the edits typed, not with how often each is kept.

Whatever else is written for each edit undoes this. The mark that a run ended
mid-work (be-host-core's `keep_clean_mark`) is a commit of its own, so an edit in the
map does not count as work under way (`could_end_now`).

**One process per data directory.** The refs database keeps one origin per block for this
device (`refs::OpenEdits`), so two processes on one data directory would number edits under
the same origin. `be_host_stack::refs_in` locks `be-refs.lock` in the directory for the
process: the hosts of one process share the database, and another process is refused with
"Another be-host is using this data directory". The be-host binary hands a second launch over
to the first before that (`instance.lock`). The web build takes no file lock: the `block-files`
Web Lock already keeps one tab the owner.

**Create, define, move and duplicate** are kept on the device and wait in the
outbox, online as offline (`Peer::keep_creation`, `keep_definition`,
`keep_move`), and the loop starts a drain for them; the loop never waits on the
server for them. What follows such a block waits behind it: its publishes stay
in the outbox while a creation, move or define of it waits
(`Peer::publish_sealed`), a block made under it waits behind its parent's
creation (`Peer::create_block`), `Peer::summary` answers from the device until
the server knows it, and a listing the server answers is laid over with what the
outbox adds or moves, or the server took while it was out
(`Peer::with_outbox`). A block opened before its creation is
sent opens as offline does; once a drain sends it, the replica seals what it
ordered and joins (`Replicas::created` asks for that seal once, while it owes one
and none is on its way). A command that needs the server to know a block waits
first for a drain to send what this device made of it (`Tasks::sent`; what reads a
tree in the lane waits for the whole outbox).

**Calls to the server.** What is asked of the server and answered (share, list
access, read a head, leave, members, contacts, links, invitations, agents,
mutes, push endpoints) is one function in be-host-stack/src/calls.rs: it says
what the worker must know of the call before it runs (`Ask`: its block, whether
it changes who holds the keys, what it is refused with offline), holds what runs
there, and answers a future. A call is sent as it is made, not as its answer is
first waited on. Calls run in a lane beside the loop (`worker/served.rs`): one
at a time, in the order sent, each in a task, so a server that stopped answering
holds up only the lane. Every call takes its turn there, muting and push
endpoints too, and only the connection's end cuts one off. They count as
unsynced, not busy (`Shared::serving`).
Offline a call is refused to the caller, who shows it where the person acted;
one that changes something (not `Ask::reading`) and was cut off once sent is told
as perhaps done, since asking again could do it twice. Neither is kept for later,
and neither is the host's error. Order: a loop command waits while the lane holds a
block it needs (`Command::needs`); one that is not order-safe
(`Command::order_safe`: it may reach blocks it does not name, as a version
command or an import reaches a tree) waits until the lane is empty; a change to
what a block holds (`ChangeChild`) waits for the version commands there; and none
overtakes a command deferred before it that needs one of its blocks. An edit from
an editor or an undo (`Command::types`) waits for none of that, nor for an
upload of another block, only for its block to be imported or made, and opened (by its
own editor) or replaced: until a replica has it, it is in memory alone. An undo
is refused, with a notice, while a child's change of its block waits (`Ran::moves`), as it would
take back what was done before that. `Keep` (the app
going to the background) is not answered while anything the person made waits
(`Command::makes`) or an import is yet to be kept.

No call's part in the loop waits for the server (`in_loop`): one that did not answer would hold up
all typing. Two commands still do (`apply`): a move of a block this device never saw
(`Command::SetParent`) and new content for a block that is not open (`Command::Replace`). What a call needs of both is read in a task beside the loop, or in the lane
where two at once would clash (a thumbnail kept), which enters the loop for the replicas'
part alone (`from_loop`, `LoopCalls`). A restore
reads the version so and then has the replica replace what the block holds. A stack that stops
finishes it first (`Tasks::finish`). A seal and a replacement are answered only by the server, so
the loop starts them and a task beside it awaits them (`Replicas::seal_all`, `replace`). A
replacement comes to one of three things (`Changed`): made, not made, or asked of a replica that went
before it said (`Unsure`), which the person is told as may have been made. An answer the server
owes changes none of that: the replica makes it on this device all the same. Not made, or in
doubt, it is not given again as the replica opens again (`keep_what_came_of`). An open block whose
key the lane rotates is resealed once that command ends. A version command (merging included) is
split: the loop has the open replicas seal, and the rest runs in the lane
(`Served::version`), which waits for those seals and for the outbox to be sent and then reads and
writes the server between steps, reaching the replicas and type modules through
the loop (`version::Reach`, `LoopCalls`: describing, applying and merging
content, moving an open replica to a head it published), so a server that
stopped answering holds up only the lane. A merge reads its sides from the
server in the lane first, so the loop finds them on the device. An edit the
server was sent and had not answered as the connection went is in what a command
reads as any other is: the replica seals it on this device
(projects/be3/guides/blocks/client.md, `Commit::unanswered`). What is typed in the checkout itself
meanwhile is kept too: the command writes over the newest head, reading it again if it
moved, and the replica gives what it has not sealed over what the command wrote.

A copy and an export are calls that read a tree (`Ask::tree`, files.rs): each has the loop
seal the open replicas, sends the outbox, then collects the tree, reaching the replicas
through the loop, and holds no block, so edits to it go on meanwhile.

What is read or written with the open replicas and answered (a block as a file,
its versions, its thumbnail, a file stored for an editor) is a function of the
same shape that runs in the loop (`calls::in_loop`): what it says of itself
(`LoopAsk`) is what it waits for (`After`). One that reads no tree and asks the
server nothing in the loop waits only for what was sent before it about its own
block (`After::Nothing`), so none is held up by a call elsewhere that a silent
server doesn't answer. `from_loop` is for one that answers after its turn, as what
waits on the server beside the loop does.

## The graph mirror

`be-host-stack/src/graph.rs` mirrors the part of the server's graph something
in the host is looking at: a `Node` per block with type, author, parent,
access, references, unsealed `BlockMetadata`, `locked` (no key opens it), the
server's `size` and `tree_size`, and its `changed` and `entry`. The host never
lists the whole organization. The organization's settings lie at the root but,
as in the server's `Children(Root)`, are no root block: held when something
asks for them, they are never in `Query::Roots` (`Graph::organized`).

No summary names what a block references, so the tree's shape comes from
parents and a node's `references` (in its content's order: a folder's order,
its links) from its content: its open replica's report (`Graph::refer`), or
else read from its head by the worker (`read_references` in worker.rs,
`Peer::references_of`) and kept per head (`Graph::read`, which a replica's last
report joins as it closes), or for a block with no content yet its metadata's.
They are `None` until read. The worker reads them for every node it holds that
this account may read (`Graph::take_to_read`: what is asked for first, at most
`READS_TAKEN` a take, `READS_AT_ONCE` at a time, skipping a head that moved on
while it waited, and only after something changed, which costs one scan of the
nodes), so a folder's order, and whether a collapsed row in a
file tree or picker has anything to expand (`BlockInfo::references`), are read
without opening it; `ready(Query::References | Query::Children)` waits for the
first read. Until then a child is held as the server says (`BlockSummary::held`,
`Graph::holds_in`), and backrefs are the server's listing, except that a block
whose content is open, or read at its head, counts among another's backrefs by
what that content says, in the graph's listing as in its query (`Known::current`):
an edit not sealed and sent yet (a child added to a folder) is ahead of the
server, while references read at an older head say nothing of now. At a new head the
references read at the last one show until it is read, and a child the server
says is held counts as held meanwhile, so one another device just added never
reads as deleted. Offline the read answers from content this device kept (the
vault holds the commits it read); a read that failed for a reason that may pass
(a fetch cut off) is tried again on the server's next answer, `READ_ATTEMPTS`
times; then, or at once for one that lasts (no key, forged, undecodable), the
head is not tried again until a new connection or new keys
(`Graph::read_failed`, `unread`, `keys_changed`), and its `References` query answers the server's listing
meanwhile, in the order of ids.

The stack tells the host what changed rather than being polled: it pushes a
`Changes` notice (the graph, contacts, storage, stale blocks, search answers,
notification modes, and the blocks whose content changed) into every
`ChangeWatch` (`be-host-stack/src/changes.rs`) as it happens, merged until the
watcher takes it, and the first change after a take wakes the host; a new
watch, and every watch when the stack starts or stops, hears everything.
be-host's core, each app runtime's instances, the compositor and the input
remapper each keep one, take it once a frame, and read again only what it names.

The account's storage against its quota is not in the graph: while an editor
watches `StorageUsageWatch`, be-host turns on `be_host_stack::watch_storage`,
which follows the server's `account.storage-changed` stream (opened again on
reconnecting) and publishes each value; a stream that ends while connected
sets the stack's error.

Everything asks the mirror through `Query` (`Roots`, `Detached`, `Shared`,
`Children`, `References`, `Backrefs`, `Parents`, `Block`, `Subtree`), and
asks again when a change notice says the graph changed. Askers declare what
they want with `be_host_stack::want(owner, queries)` (`Owner::Editor` per app
instance, `Owner::Open` for open blocks' parents, `Owner::Host`,
`Owner::Version`, and `Owner::Root` for the blocks a root guest asks the editors
of, which wait until the stack read their listing).

- **Listings.** The graph turns what is wanted into its `Listing`s (the
  server's, and `Block` for one block's summary), expands `Parents` and
  `Subtree` as blocks arrive, and fetches new ones together in a task
  (`spawn_listings`), so a slow listing never holds up an open or an edit. The
  loop's other background requests are `worker::Tasks` too.
- **Dropping.** A listing nobody wants is dropped with every block only it
  held; the server keeps nothing for it.
- **Heads.** An open block is listed at the head its replica reports, whatever a listing says,
  unless the replica is `behind` (`Host::status`): one that joined on the head its session's
  journal starts from, which the server's went on past. Version control reads what is listed.
- **Readiness.** A query answers only once its listings loaded
  (`be_host_stack::ready`), so an editor never sees a loading folder as empty.
  A refusal is an empty answer only where it says the block the listing is of
  is not there for this account (`not_to_be_read`); a server in trouble fails
  the listing (`be_host_stack::failure`), as what is empty may be made anew.
  A listing that failed for now (`ClientError::is_for_now`) is asked again by
  itself after a growing wait, and at once as the app comes back or on a new
  connection (`Graph::ask_again`); it goes on saying that it failed until it is
  answered. Try again asks for every one that failed, which then show as
  loading: the page of a session that does not open offers it, and an app beside what it
  could not list (`FailedPane`, the rows of the files; `Editor::try_again`), which it is told
  is loading again (`BlockValue::Waiting`). What this device kept of it answers meanwhile
  (`Peer::kept_listing`), but never a part of it that would show as all there is: what a block
  references counts as kept once it was listed, or once every block its content names is known here.
- **Following trees.** Each node names its entry point (`Node::entry`, the
  server's `BlockSummary::entry`), and the graph counts the nodes it holds in
  each (`Follow::nodes`, kept as nodes are inserted and removed, so following
  costs nothing per change beyond the node changed): the first node in an
  entry's tree follows it from the sequence it was read at, the last one out
  unfollows it (`take_follows`). So the host follows only the trees of what it
  shows, a few entries, never a listing. `Event::TreeAdvanced` marks the entry
  to read (`Graph::advanced`, once more if it advanced during a read), and
  `read_trees` reads its `tree` pages from its cursor, in a task: the
  graph takes only what it holds or a listing it holds would list
  (`Graph::followed`, `holds_or_lists`), so a page's changes in folders nobody
  shows cost nothing more; a block a page changes has its `Backrefs` listing
  read again (the server touches the blocks a change starts or stops
  referencing); a held block that left the tree is read again wherever it went
  (a `blocks` query) or forgotten, before the tree counts as read. A read
  refused (the tree is no longer the account's) reads again the listings
  holding what lies in it (`follow_unread`), so what was shown of it goes.
  Every head this device learns moved on from one it knew, by any read,
  reaches the open block's replica with the next pass of the loop
  (`Peer::take_moved_heads`, `Replicas::heard_head`). `Event::Roots` lists
  again the top, the trash, Shared with me and the open settings, tries again
  every tree whose read was refused, and reads again the blocks the account may
  only know exist, which name no entry and so are in no tree it follows
  (`Graph::roots`). Each such
  block the mirror holds is followed by itself (`Graph::known`,
  `Peer::follow_known`, `Topic::Known`), and read again, by the same following
  read, as the server tells it changed (`Event::KnownChanged`), up to the most
  the server follows for a connection; one it may view now, or that is gone, is
  let go. Reconnecting or falling behind re-lists everything and reads every
  followed tree again from its cursor. The mirror keeps the newest
  `changed` per block (`heard`) and drops anything older, so a late answer
  never undoes a newer one.
- **Local changes** (`create`, `set_parent`, `define`) apply to the mirror at
  once and are pending for that block: the mirror ignores the server's echoes
  until the change is settled, then refreshes. An open block's references come
  from its session's content, so a new child is listed before it is sealed.
  Once the drain sends a creation, the server's answer to it, the block's
  summary, joins the mirror (`Graph::created`): its folder is listed again only
  if an answer from before the creation is on its way.

## Metadata

`be_block_content::BlockMetadata` is two maps from key UUID to a value's
be-wasm-schema bytes (`metadata::encode_value`): `defined` (chosen by someone:
`NAME`, `LOCAL_ID`, the artifact source) and `derived` (said by the content:
`INTRINSIC_NAME`, `THUMBHASH`). Keys are typed constants
(`MetaKey::defined`/`derived`), so a new key, a third party's included, needs
no format change.

A value holding a `BlockRef` is a reference the peer publishes with the block,
so backrefs and `KnowExists` see it and a parent holds what its metadata points
to (its settings, an edit kind, its search index, its thumbnail:
`be_block_graph::held_by_metadata`). Such blocks are not children: apps get only
what the content refers to (`BlockInfo::references`), so a folder never lists
its settings or tags.

Metadata travels with content: every commit carries it, and `Publish` carries
it sealed with the block's data key, so the server stores it in the step that
moves the head. A save takes `defined` from the head it builds on and
recomputes `derived` (`be_block_content::derived_metadata`); a merge merges `defined`
key by key (`BlockMetadata::merge_defined`). Unknown defined keys ride along;
unknown derived keys are dropped on a new save, since they describe old
content. `Peer::define` publishes a commit of the current content with new
metadata, or a `publish` with no commit on a block with no content yet;
`be_host_stack::define` and `set_name` apply it to the mirror first, and
`describe_implicitly` keeps an open block's derived metadata current until it
is saved.

## Unread counts

A type that counts what the account has not read (`be_block_content::Unread`,
projects/be3/guides/type_modules.md, "The protocol"; chat's new messages) gets its count on
its node, `Node::unread`, and so on every `BlockInfo` an app is told
(`unread`), without a replica opened per row. `be-host-stack/src/unread.rs`:

- **Reads.** Where the account read up to lives in an owner-only settings kind
  the type names (`type-info.reads`, `KnownKind::reads`). be-host resolves the
  account's layers of each such kind (`unread::kinds`,
  `RootSettings::reads_moved`) only as the stack's changes move them (the
  graph, a layer's or the settings' content, the modules' kinds), and sends
  their content's bytes to the worker when they changed (`unread::publish`,
  `Command::Reads`, and `Start::reads` for a stack that starts), as it does the
  offline choices.
- **Places.** When a reads kind's layers or the known kinds move, each type
  counting from it has its module pick each block's own place out of them
  (`Replicas::places`, `Unread::places`), as bytes only the type reads. The
  blocks whose place's bytes changed are looked at again; a type's first places
  have every node looked at. Places a module could not pick are picked again
  when the device connects again.
- **Counting.** A pass (`unread::step`) looks only at what moved: the nodes the
  graph moved since (`Graph::take_to_count`), the blocks whose place moved, and
  heads that loaded; every node once the known kinds move. A node this account
  reads whose type counts and whose count at its head and place is not known
  is counted (`Replicas::unread`, with its place alone) from its head as the
  type loads it, which a task loads and holds until it is counted
  (`Counting::heads`), and for a type with a signed log from the log's latest
  entries too (`be_block_content::UNREAD_ENTRIES`, `Peer::read_log_tail`),
  which follows the log: an append told of (`Event::Appended`) counts the
  block again (`Counting::appended`). A node read again from a listing keeps
  its count (`Graph::insert`) until it is counted again. A type whose manifest says `counts_unread` has its module started
  once a node of it is held. A count that fails (offline, no key, a module
  error) is not tried again until its head or place moves, or the device
  connects again (`Counting::reconnected`).
- An open block is counted from its head and log too, so a chat message
  counts as the server takes it.

Tests: be-host-stack's
`a_chats_unread_count_is_counted_from_its_head_and_the_accounts_reads`,
`a_move_of_one_chats_read_place_recounts_that_chat_alone` and
`an_unread_count_that_failed_offline_is_tried_again_on_reconnecting`;
be-sdk-test's store counts the same way (from the head and the log's latest
entries, with its place picked out of every block of the reads kind it holds),
which be-app-file-tree's
`a_chat_row_counts_its_unread_messages_until_they_are_read` uses.

Where a block is shown, its count shows the same way: a `CountBadge` with the
name bold on a file-tree row and a block picker row (`TreeRow::unread`), and a
`CountBadge` beside an editor tab's title (`Workspace::tab_unread`, `DockTab`
`unread`); be-app-workspace's
`a_block_tab_shows_what_is_unread_in_its_block` and
`the_pickers_rows_show_what_is_unread_in_each_block` paint them.

## Search

Full-text search over names and content (`be-host-stack/src/search.rs`; what is
set aside: projects/be3/plans/deferred/search.md). The server never reads content, so clients build the
index and search it locally.

- **One index per root block** (a workspace, My files): a block of
  `be_block_graph::SEARCH_INDEX_TYPE` under the root, named by its
  `SEARCH_INDEX` metadata, so it is held by the root and never listed among its
  children. Its access is exactly the root's, whatever its own authorship says
  (`BlockNode::is_search_index`, `level_below`), so a block shared alone never
  reads its tree's text through it. The server holds to the type and parent,
  since it cannot read metadata: an index lies under a top-level block, one held
  per block, never moves under another block (it would read that tree's text as
  the new parent's), takes no grants of its own, and making or dropping it needs
  Edit on the root. It rotates with the root's subtree like any block below it.
- **A block that leaves the tree** (moved to another root, trashed, its text
  deleted) is not masked yet: its text stays in the old root's index, which
  every viewer of that root can read, and only `show` hides it by access. Treat
  a moved or trashed block's old text as still readable by that root's viewers
  (projects/be3/plans/deferred/search.md, "Limits accepted").
- **The content** is `be_block_search_index::SearchIndexContent`, a
  `be_lib_search::Index` kept as the block's parts: the header first (all a
  replica loads, `Loads::FirstPart`), then every part the header names, read by
  range. Two sides merge by parts (`MergeParts`, the union `Index::merge`
  makes); it is registered with the host's own types (`be-sdk-type-host`).
- **Indexing.** A head this device's session moves (`Host::status` with
  `owner`) queues the block (`Searching::sealed`), as does a block made here
  (`Command::Create`), one imported, and one moved under another root with what the
  mirror holds below it, once the move is taken (`search::block_moved`), which has both
  roots caught up again for what it does not hold; one under a
  detached block, or under one whose move to another root the server has not taken, waits
  until that is placed (`Searching::held_back`), so no text reaches an index the block
  may never belong to, and one whose workspace has no index yet waits for it
  (`will_want_index`), so no search is complete without it. Each round of the worker's
  loop takes the queued blocks whose root it may edit, reads each one's name
  from the mirror and its documents' text at its head with `search-text`
  (`Replicas::search_text`; a type that answers nothing is found by its name;
  a head the index already holds the block at in full is not read again, as a
  local account's device queues each seal twice),
  and for a type with a signed log its log's documents (`log_puts`,
  `Replicas::search_log`): one per entry the type says is searchable, keyed
  `log.` and the entry's place, put or removed as of the arrival of the entry
  that last changed it, read on from the furthest place the index holds a
  document of, at most `LOG_PER_ROUND` entries a round. A head reindex leaves
  those alone, an append told of queues the block (`Event::Appended`), a
  redaction told removes its entry's document for good, whoever redacted it
  (`Event::Redacted`, `Searching::redacted`; `search_log` also drops a
  redacted entry it reads, keeps nothing a forged entry says, and never
  brings back a redacted entry's text), and a
  log document's snippet reads its entry and the ones after it again
  (`text_of`). It hands each index one batch in a task, which applies it to the index's
  newest head and seals the commit into the outbox: it is saved offline-first,
  published by the next drain, and two devices' batches meet as a diverged
  block that merges by parts. Offline it goes on the newest head this device holds whole
  (`head_of`). A batch the server refuses is no unsent edit of a person's: it is let go
  of (`let_index_writes_go`), and the root is caught up again once this account may
  edit it. A workspace (`WORKSPACE_TYPE` at the top) with no
  index gets one as soon as a device that may edit it sees it in the mirror,
  and the mirror has no change made here to it still waiting for the peer
  (`Graph::changing`): My files is in the mirror before the peer keeps its
  creation, which pins the root of its log that the index's parent record
  names, so an index made in between is refused as locked. Settling the
  change moves the graph on, which looks again. The index is
  made in a task, then named in the root's metadata from the loop once the
  root's open replica has sealed its edits, as a define command is, so the
  define never lands under a moving session, and, for a root the server has, once the
  server took the index. One refused is let go of like a batch. The loop reads one block a round,
  passing over those the index holds as they are, and gathers what it read
  (`Gathered`) while more waits for that index, up to 64 blocks or 1 MiB of text,
  since each write is a commit of the index whatever it holds. It asks only a
  type whose module already runs: starting one, or retrying a define each
  round, would stall the opens and edits behind it. A document's
  text is indexed up to `MAX_TEXT` (1 MiB) bytes, with a rest every few hundred words or terms
  (`be_lib_search::Parts::rest`), so the stack's other work goes on meanwhile. Blocks whose index has no
  head on this device yet are parked until it has one, not queued each round.
  The host is busy (`Searching::busy`, which tests settle on) while a workspace
  it may edit wants an index and has none, while one is being made or named, and
  after a define is sent until the root's summary is read again, so the size the
  files pane shows is the server's with the define in it; a define still in the
  outbox after a drain that ended since is not waited for. Naming is tried at most
  eight times, and a refused define gives up on the root with an error shown, until
  this account's access to it changes; a root whose index could not be made is tried
  again when the mirror next changes or the device connects again, with no error
  shown when the server could not be reached or did not hold the root yet
  (`search::not_there_yet`). A root that was left or can no longer be edited
  drops its index and the blocks waiting for it.
  `Searched::complete` is true when nothing this device could index is queued,
  being made or written; an edit on a root it cannot edit is never queued.
- **Compaction.** A batch's write also compacts a few segments
  (`SearchIndexContent::compact`), none whose merge reads more than
  `MERGE_BYTES` (8 MiB), so no edit waits on a large merge. A merge streams:
  be-lib-search's `merge_segments` reads each input part forward a window at a
  time (`scan::Window`, about a sealed chunk: up to five per input) and merges
  the inputs' documents (twice: new local ids and offsets, then the records)
  and dictionaries k-way. It holds two `u32` per document, each input's
  deletion bitmap, one term's whole posting list with its positions, and the
  table chunks the moved documents' entries live in (`table::Edit` loads each
  chunk it changes). It writes its four parts through a `PartsOut` as it goes
  (`Written::saved` names them); be-block-search-index's `SavedParts` answers
  the saved part each became, and be-host-stack's `Saving` seals them a chunk
  at a time with `Vault::part_writer` under the index's key. The parts it saves
  are `Held::Saved`, reused by the commit and uploaded by its drain. `Saving`
  keeps each finished part pinned (`Written`) until the commit is sealed into the
  outbox; a compaction let go of (the head moved, a read or a seal failed, the
  host stopped mid-merge) leaves its parts noted as unnamed, and the host removes
  them while it is quiet (`collect_unnamed` in the search loop: the idle pass's
  conditions short of rest and search being on, and no import under way, passing
  over the open blocks that owe a seal; projects/be3/guides/blocks/client.md, "Unnamed
  parts"). A compaction never merges a segment it wrote itself, which would drop parts it
  sealed already; the next compaction does. What the cap leaves
  (`SearchIndexContent::merges_over`) is merged while the host is idle
  (`compact_idle_indexes`): nothing queued, written or caught up for search, no
  search running, no command waiting, the outbox empty and no module working.
  One index at a time, a commit a pass, with merges of any size, sealed and sent
  like a batch (it counts as one being written, so the host is busy meanwhile and
  that index's batches wait). The mirror follows each index the pass may
  compact (`Owner::Search`), as it reads the index's access there and no search
  need be open. Only the device that wrote an index's last batch
  compacts it: `Searching::last_written` keeps the head each write here left,
  and the pass looks only at an index still at that head locally and on the
  server as far as this device knows, once per head, so two devices never make
  the same merges and nothing is loaded for an index no write here moved. The
  pass also waits for the device to be at rest as the host tells it
  (`Lifecycle::Rest`, through `be_host_stack::lifecycle`; under a root the root relays
  it to the stack's instance): the person away and the device on mains
  power. be-host's login session says away while its screen is locked or its
  screens are off for want of input (`DesktopHost::idle`), and reads power from
  UPower's `OnBattery` (`be_host_services::battery`); a host that
  cannot tell leaves both true, so the pass waits on its own idleness there.
- **A damaged index is made again.** It is only worked out from the blocks, so what a write or a
  catch-up finds damaged is written over with an empty one (`search::remake`), whose
  watermark has the root's next catch-up list every block. One a newer build saved is left as it is.
  What this device wrote to its index and meets a damaged one on the server is let go
  (`search::let_go_over_damaged`), and the root caught up again; met with a newer build's, it waits.
- **Catching up.** When this device is connected and may edit a root whose
  index is named, `start_catch_ups` asks `Peer::changed_since(root, watermark)`
  (the index's `Index::watermark`) once per connection: the blocks it lists
  (commits from devices that never index, imports, blocks moved in) are queued
  like a sealed block, once the mirror has where they are now, or read from what
  the call said where it lacks them
  (`Searching::caught`, a type's module started for them), the blocks that left
  are masked (`Batch::removed_blocks`, at the time of the catch-up; a block that
  comes back is stamped after the mask), and the watermark moves with that batch
  once everything the catch-up queued is indexed. A block a catch-up listed whose
  commit cannot be read holds the watermark back; after `MAX_READ_FAILURES` reads in
  a row it is let go, so the watermark moves past it, and kept in the refs database
  (`Peer::let_go`, this device's own state, never in the index) to be read again when
  each later catch-up starts, after a restart too, until it is read or is no longer
  indexed. The watermark moves only as a catch-up settles, so the next one lists
  again what this device indexed since: a block the index holds at its listed head
  is read, not written. A block sealed here whose read fails is not retried at once: it waits
  for its next change or a catch-up that lists it. A block listed before its
  content was published is caught by the next catch-up, which is after the next
  connection. The host is busy while one is due or running. A search that is
  shown is shown again whenever the mirror moves, so a hit whose block left what
  the search is within drops out at once.
- **Searching.** `be_host_stack::want_searches(owner, asks)` names the searches
  an owner shows and `searched` answers each (a change notice says when one
  changed). A search runs in a task over the index of every root the account
  views in the mirror (or of `within`'s root), reading only the parts it needs
  with `Peer::read_part`, and again whenever one of those indexes' heads moves.
  What it leaves out (another type, `except`, `outside`) takes no place among the hits: it
  reads more of an index's while too few of them are left (`run`): the best 50 first (`HITS`), then
  the best 400 (`HITS_MOST`) and no more.
  Where an index had others still and too few were left, the answer says so (`SearchResults::unread`).
  Of hits with one score the newest commit comes first, then they go by name and by the
  folders they lie in (`rank`). Blocks made together, as by an import, are committed at one
  time, so more are read too while others as good as the last shown are left; of more than
  `HITS_MOST` in one index, which are read goes by their commits' ids.
  The loop then cuts the shown hits' snippets (`Query::snippet`) from their
  documents' text (`search-text` with the hit's key), kept per document and
  head, and drops hits the mirror shows
  detached, unviewable or not asked for (`finds`); it lists each hit block
  (`Owner::Search`) and shows a hit only once the mirror holds it. An answer is
  complete only while it answers what the indexes hold now and every hit it
  found is listed: one an index change runs again (`forget_answers`, or a run
  that started before it) keeps showing its hits, not complete, until the new
  run's snippets are cut, so a reader never sees the hits go meanwhile.
- **Opening a hit.** The picker's and the file tree's hit
  rows (`Editor::open`) open a hit's block with a
  `search-location`: its document key and the words its first match covers. A
  phrase matches only where its words are in a row, as one range
  (`Query::matches`), so the first match is where the text first matches the
  query and the first place its words occur is the hit's.
  be-host keeps it (`reveals::Reveals`) until the editor showing that block
  is open, a few seconds at most, then sends it `editor-event.reveal`; a later
  open of the block, or its editor closing, lets go of it. be-sdk hands it on
  as `Editor::on_reveal`, whose callback the text app sets once its
  content has loaded and its saved position is back. It selects the first place
  the words occur as whole words, compared as the index folds them
  (`be_lib_search::fold`); an editor that supports no location ignores it.
- **Apps** watch a search with `blocks.search` (`Editor::search` in
  be-sdk-beui). It answers the blocks whose names match first (`SearchResults::names`, "The table of
  names"), then once the index is searched (`searched`) the hits too, which the file tree's filter lists
  under "In content" and the picker under "Contents". With no text it answers the newest `most` of its
  `types`, and either way the types of all there are (`SearchResults::kinds`).

## The table of names

`be-host-stack/src/names.rs` finds a block by name among all this account may
view, shown here or not. Each search wanted that is within no block is answered from it
(`Seen::named`), of its `types` alone if it names some, none of `except` nor lying in `outside`
(`Names::asks`): at most its `most`
(`NamedBlock`), and whether there are `more`, each with the names of the blocks it lies in, the outermost
first. Each word of the text must start a word of the block's name or of one
above it ("bud coast" finds Coast/Budget); words are cut and folded as the
search index's are. Whole names come first, then blocks with every word in
their own name, then those a folder's name matches, and among equals the last
opened here, the shortest name, the newest change (as the server counts them,
`BlockSummary::changed`; one it has yet to take is the newest), then by name and by the
folders they lie in (`Names::by_name`). Each block of an import is a change of its own here,
the last one sent the newest. With no text it is the newest of those types, or of any type the last opened here first.

- **What it is made of.** The table is in memory: a row per block (name, type,
  parent), the rows in each block, and every word in order. It is made from the
  summaries this device keeps anyway (`Table::Summary`), so it works offline
  and after a restart, and holds what the device made or renamed itself. The
  refs note each summary kept or dropped (`Refs::take_touched`), and the worker
  reads those into the table, 500 a pass and only once the listings it shows
  are in. A row whose key is not here is read again as keys arrive.
- **When a search is answered again.** As a row changes, or which blocks are deleted, all it reads of
  the graph (`Graph::holdings`). What a block holds is neither: an edit runs a search again only as the
  server counts it (`BlockSummary::changed`), by which matches as good as each other are ordered.
- **Whether it is whole.** A search says it is `listing` while a tree is still to be listed or
  what was listed to be read, so more names may come; offline it holds all this device knows.
- **What fills it.** The server is asked once for the whole tree of each entry
  point the graph follows (`Peer::changed_page`), one at a time in the
  background, and `Peer::listed_through` keeps how far that came
  (`Table::ListedThrough`). From then on the graph's own reads of what changed
  in a tree (`read_trees`: on each connection, and as the server says so) keep
  it up. They start at that sequence where it is earlier (`names::since`) and
  move it on only once it is read where each block that left went
  (`names::followed`, `Peer::follow_out`). The server forgets what left a tree
  after a month (`DEPARTURES_KEPT`), so after an absence nearly that long the
  whole tree is listed again. A server restored from a backup (`ServerInfo::database`
  differs) numbers its changes from the backup on again, so every tree is listed
  again (`Refs::server_restored`).
- **What empties it.** A workspace not kept offline is forgotten as the stack
  starts and stops (`Peer::forget_offline`), its sequence with it, so it is
  listed whole on the next start. A block the server says is not there for this
  account, and every block in a folder taken back (`names::let_go`), leaves no
  summary or name on the device, unless something of it waits unsent; its keys
  stay. A block made here whose creation the server has not taken is never
  asked about, so no answer lets go of it (`Peer::follow_out`).
- **What a find costs.** It never walks the table, one without text apart, which reads
  every row of its types. The rarest word gives the
  candidates: the blocks with it in their names, and those beneath them or
  with another of the words, whichever are fewer. Each is checked by reading
  its path upward, every folder once, so a folder renamed or moved is one row
  changed. The path also leaves out what is deleted, as the mirror says where
  it holds the block and else as its summary does, and what lies in something
  this account may no longer view.

## Thumbnails

A block's picture for the files' tiles and other previews, kept so showing a folder again
starts no editor (projects/be3/decisions/a_thumbnail_is_a_block_its_block_holds.md).

- **The block.** A `be_block_graph::THUMBNAIL_TYPE` block under the block it pictures, named by
  its `THUMBNAIL` metadata, held like a search index: exactly its parent's access
  (`BlockNode::takes_parent_access`), no grants, share links, ownership offers or moves (the
  server refuses them by type, `held_kind`), one held per block, a day of old states kept.
  Search, `be sync`, block files, duplicates and version snapshots leave it out
  (`be_block_graph::held_by_metadata`). Its content is `be_block::ThumbnailContent`: a PNG of at
  most `THUMBNAIL_PIXELS` along its longer side, its header naming the `source` (the manifest
  root of the commit it shows, so a rename or define leaves it current), the
  `app` that drew it, whether it is `empty` (the block had nothing to picture: a preview shows its
  label instead, `ShownPreview::Empty`), and whether it was drawn in a `light` theme: a picture has no background, so it
  is shown in a theme like its own alone. It is current while its `source` and `app` are
  still the block's; a stale one is still shown while a new one is drawn. Every preview draws its text at the usual size, whatever the
  person's, as others see it too.
- **Reading and writing.** `be_host_stack::thumbnails::read` answers the
  picture, whether it is current and the block's `source` now, beside the worker's loop; a
  render keeps that `source` from before its editor opens and writes it, so edits made while it
  draws leave the picture stale. `keep` (in the loop) needs Edit on the block and no
  unsaved edits of it: the first write makes the thumbnail block and defines `THUMBNAIL`, later
  ones seal new content (only its header when the picture's bytes are the ones it holds,
  `next_content`), all through the outbox, so a render made offline is published by the next
  drain. Two devices that both make one leave an extra that no reference holds: it stays, unheld
  and listed nowhere, until its block is trashed; redefining `THUMBNAIL` keeps one named. A
  `THUMBNAIL` naming anything but a `THUMBNAIL_TYPE` block under this one names none (any editor
  writes metadata), and the next write replaces it, as it does one that does not decode. One commit holds at most
  `MAX_THUMBNAIL_BYTES`, which the server holds it to as it does a search index
  (`max_thumbnail_bytes`). A picture is kept on this device alone where it would take one from
  others: by a reader without Edit; and in the other theme than a shared one that is current. So is any
  whose render was given anything of another block (below), whoever may read that: who may changes with no
  edit of the block, and whoever reads the block may read all a shared picture shows. This device's own
  keeps what it was given beside it (`KeptHere`), a content by its `source` and a listing by its hash: it
  is stale once one stands otherwise, and is forgotten once a block it was given cannot be read any more
  (the server is asked once of all of them the mirror does not list). What could not be read as it was
  kept (`UNKNOWN`) equals nothing.
  There is one own picture a block (`Peer::keep_local_thumbnail`, the refs table `LocalThumbnail`, its picture apart in
  `LocalThumbnailPicture`, which loading a scope skips): sealed under the block's current key,
  at most `LOCAL_THUMBNAIL_BYTES` per organization, those shown longest ago going first (their
  shows kept across restarts), shown only while the mirror says the account may read the block
  and each in it, and forgotten once it may not, its key is no longer current or the account loses the block,
  never synced. A read answers the one of the theme asked for, a current shared one first
  (`thumbnails::chosen`).
- **Drawing.** Under a root a preview first asks the stack's instance for its thumbnail
  (`be3:stack`'s `thumbnail`, be-sdk-root's `children/thumbnails.rs`, whose `next_turn` says what
  each does next). One that is current, in the theme and of its place's shape is offered to the
  placer's app as its picture (`host.offer-png`). Else its editor draws it for its preview view, at
  the thumbnail's size, and the host reads a frame with nothing loading back, offers it to the placer
  at once (`host.keep-picture`, answering the PNG) and the root has the instance keep it (`be3:stack`'s
  `keep-thumbnail`): the editor closes with no second ask. A thumbnail has one shape, that of the place
  that drew it: while it is current, a place of another shape draws a picture of its own, which is not
  kept (`own`). Nor is one that lacks something (`Contents::whole`): a preview inside it failed or came
  late, or the view itself says that it lacks something for good (`presented-frame.failed`), which ends its
  render as any other does, shown there and not kept. One inside that cannot be read or is gone, that no
  app opens, or that is the block drawn itself, lacks nothing: it says so in its place. One that is open above the block
  drawn is left out there alone (`Contents::above`), so that picture is not kept either. Pictures are decoded and offered at most `THUMBNAIL_PIXELS` along a side (`pixels_of`,
  `MAX_PICTURE_SIDE`). Nothing is drawn in a place under a pixel high or wide. On a host that draws
  nothing (`surface.render` false) a preview is drawn live; a block whose editor draws no preview gets
  its label.
- **What a render was given.** The stack counts what it answers the editor of a preview about any other
  block (`be_host_stack::given::Counted`, for an editor `count_given`): its content, asked for or
  refused, each block it was shown where it places it (`show-children`), though it places it no more, what
  a query lists, of nothing too, and all else it cannot tell apart (`GivenOf`). Not
  counted are the block's own content, name and head, what its own content references while that is
  nothing, the app's own data, the account's standing and what a GET or HEAD fetches: no app may fetch an
  address that a person wrote in a block, which could answer this device alone. Who else is there
  is not sent to such an editor. The root asks for it as it takes a picture (`be3:stack`'s `given`): of
  the picture's editor and those placed in it, with what the pictures in it were given, and of when each
  shows its block (`given_in`), all merged: what two of them were given as it stood otherwise is stale
  from the start. Past `MOST_FOLLOWED` the access to a block is not followed one by one
  (`GivenOf::More`): the picture then goes once a listing it was given changes, as any of its blocks may
  be readable no more, and is not kept on the device. One preview asking for a listing it does not
  draw from keeps its block's pictures from being shared: ask for it only outside a preview, as a canvas
  does for the blocks made in it.
- **The queue.** `RENDERS_AT_ONCE` run at a time, in the order asked; a place that goes takes its
  turn with it. What a render's own view places as previews is drawn in turns apart (`Editor::lane`),
  as the render waits for it. One gives up `RENDER_TIMEOUT` after its app runs, by the frame clock, if
  that drew nothing. One whose view says that it still loads gives its turn to the next and is kept once
  what it waits for has come; past `LATE_AT_ONCE` such, the one waiting longest closes its editor
  (`Thumb::Late`), as a block is whose content could not be read while the stack is not connected: all are
  asked for again as the stack connects, one as its block's head moves, and the first each time a render
  is kept. A render that fails (its editor does not open, it times out, or its picture is not kept) is
  remembered per block and `source` (`MOST_FAILED` at most) and not run again for that content; the
  preview goes on with the picture it had if that suits its place, else with its label
  (`Thumb::Failed`), which asks again in another theme or shape, and once its block's head or anything
  it was given changes. In a page that nothing shows (`EditorShown::hidden`) none is drawn, asked for
  anew or opened live: one that waited its turn there asks again as the page shows. A block
  that had nothing to picture (`ShownPreview::Empty`) and was edited meanwhile waits for its picture as the page
  comes, with no label first.
- **Large previews.** One in a place larger on screen than `THUMBNAIL_PIXELS` is drawn by an editor that
  stays open (`Thumb::Open`), shown once its own content is in, its thumbnail stretched until then. Only
  the `MOST_OPEN` largest that show are so (be-sdk-root's `children/most_open.rs`), chosen as the view
  comes to rest. The others have a picture as large as their place drawn in the queue, which stays on the
  GPU (`host.offer-picture`) and is kept nowhere; one that was open keeps the last its editor drew. A
  block an editor shows live anywhere in the root (a presentation's slide on its stage) is previewed live
  too, whatever its size, since its edits would outdate any picture (`Settling::live`).
- **Changes.** A preview that shows a picture follows the head of its block and what that picture was
  given (`shown-child.given`; `be3:stack`'s `previewed-heads` answers how each picture stands, counted
  only as the graph or what the root shows changes): once one
  changes it is asked for again, the picture staying until the next is drawn. So an edit shows once it is sealed (and, made
  elsewhere, once it arrives) and the preview had its turn: a tenth of a second for one alone, and with
  many changed at once as long as those before it take, two at a time, each up to `RENDER_TIMEOUT`. A
  block that was deleted or is shared with the person no more stands empty there: its picture goes
  at once, as does every picture that was given it and a render that draws one.
- **Preview to live and back.** They are two editors: the one that takes the other's place shows its
  last picture until it has drawn (`Editor::last`), and none if it cannot be read any more. One left for a
  preview hands on what it had only while it had drawn nothing itself.

## Artifacts

A block made from another by an exporter (its `ARTIFACT` metadata: the source,
the source's type, the exporter and its settings) is made again as its source
changes while an editor watches it (a watch of its `artifact`). be-host-blocks'
`artifacts::Artifacts<S>` keeps what editors watch (an editor that closed is
not taken at its word after), a session of each watched artifact
(`ArtifactSession`: its exporter, run headless, polled each frame), why making
one again last failed, and the `ArtifactState`s the watchers are told. Regenerate,
Unlink and settings a dialog accepted act on the metadata (`regenerate`,
`unlink`, `store_settings`) only where the account may edit the block
(`artifacts::may_change`, at the stack's `access`, so under any simulated
access), though its editors show it read-only; a watched block the account may
not read starts no session and is told no state. In the instance, making it
again asked twice before the exporter is handed it is asked once, after any new
settings. The block stack's
instance runs each exporter as a headless editor its root opens
(`InstanceArtifact`, `be3:stack`'s `headless`), as it runs host components.

## Creating and replacing

- **Creating.** An app's `create_block` carries the first content, written as the first
  commit before any later command for the block; with none the worker writes
  the type's blank content (`Kind::blank`), so a host or app can make a block of
  a type whose format it does not own. Apps pick the new id themselves.
- **Replacing.** `editor.replace_content` (`write-content`)
  becomes the replica's `Change::Replace`, or a direct publish when nothing has
  the block open. The replica stashes it as a commit (the bytes take the chunked
  upload, not the session) and submits a barrier reload of it, and the
  replacement wins: unsaved work is stashed as a parent of a later head, and
  every replica reloads it (projects/be3/guides/type_modules.md, Peers). Image, audio and PDF
  "replace" and compiled logic use it.

## Exporting and importing

A block file (`be_block_client::transfer`) holds a tree: a magic, then one
`Schema` message of its blocks, each after its parent. host-services'
`export-block` and `be download` both collect it with
`be_block_type_host::transfer::collect`, as a copy does (below): it refuses a block only its owner can
read, or one inside such a block (a block file opens for anyone, and a copy is not owner-only; the server
marks only the block made owner-only, so `collect` asks each block above, up
to one this account may not know of, and fails if it cannot ask),
and lists the tree a level at a time, leaving
out what this account cannot view and, of a file, what only its owner can read, which refuses a
copy. A block below whose summary does not read (`Listed::lacks`), or whose metadata does not open,
refuses both. What lies in the trash is left out. A tree that others move blocks in, add to or
delete from as it is read is read again, and refused if it does not rest, so the tree is of one
time. What each block holds is as it was read, which another device may have edited between two of
them. What a block references is what the content read says
(`Open::describe`), and where that does not read whole also what the server says lies in it. Each
block's bytes come from what the caller holds open (`transfer::Open`: the
host's open sessions; `Modules` alone holds nothing open), or its head with the journal replayed
(`Modules::readable`), so it works for types the host does not know (they
read the head alone). An open replica that does not answer exports what was
last saved, as readers outside its session see it, not its unsaved state. A type with a signed
log carries it too, opened with each entry's signature (`Peer::export_log`;
projects/be3/guides/type_modules.md, "Signed logs"), which verifies against the original
block wherever the file is imported; an import keeps them as the new block's
read-only history (projects/be3/guides/blocks/client.md, "Imports").

`import-blocks(parent)` takes any file, stored for the editor as a dropped one
is; given a type, one its template's `file` offers, which the type must claim too
(one that claims none, as a Game Module, takes any). Withdrawn before the block is
made, or with its organization closed or another opened by then (`files::made`, as
for a copy), it makes none and fails. A non-`.block` file goes to
`be_host_stack::files::import_stored`, as one an editor
makes a block of (`blocks.create-block-of-file`, a file dropped on a canvas)
does: the type that claims its name and first bytes, the way `be sync` picks
one (projects/be3/guides/sync.md), makes its content (`Replicas::of_stored_file`), reusing
the stored part where it keeps a file's bytes in the store (a blob's
`FileForm::of_stored_file`) and of the whole file otherwise (`from_file`). A
`.block` file is read back whole and imported (`files::import_block_file`) with fresh ids
swapped into content and references. The tree is in the mirror at once and
uploads in a task beside the loop (`worker/uploads.rs`): `Peer::queue_import`
mints keys and writes commits into the outbox (so an offline or interrupted
import is sent by the next drain), then `upload_import` sends everything
without waiting on each answer. Commands on a block still uploading wait for
it, and anything that rekeys a subtree waits for all of it. Import straight
into the target folder: moving a tree into another workspace rekeys every
block in it.

## Children, duplication and holding

Moving a block into a container, deleting a child, replacing it or moving it
among its siblings asks the container's content to change: `be_host_stack::change_child` sends the
container's replica `Change::Child`, and the type's `Root::child_edit` turns a
`be_block_content::ChildChange` into an ordinary edit, or answers that it takes
none. `change_child` hands back a `ChildChanged` that says so once the replica
answers (`Replicas::change_answered`, awaited beside the worker's loop), and
the moves, reorders and copies an editor asks for (be-host-blocks' `transfers`,
which whatever runs the editors steps each frame through its `TransferHost`)
each wait on it: a refusal leaves the block where it was and says why
(`refuse_transfer`, `refuse_reorder`, `refuse_copy`). A move adds the block to
its destination, then changes its parent, and takes it out of its source last,
so an app killed at any point leaves it in one of them at least: its parent says
which it is in, a second folder that lists it shows a link, and removing the link
or making the move again tidies that up. A source that does not let go has undone
what the move did, not a link that was there before; an answer that never came
(`ChildAnswer::Lost`) undoes nothing. The moves of one block run one after
another, and none goes into the block itself or what lies in it. Before any of that, each is
refused unless the account may edit the containers it changes, and the block
itself when it gets another parent (`be_host_stack::access`, under any
simulated); only the account's own Unfiled passes without asking, and a
container the graph has not listed yet reads as not editable, so it is refused.
A block an editor just made can be placed before the stack has made it
(`commit_child` answers later), so a transfer that gives an unlisted block a
parent waits for the graph to list it and checks it then. Unlink
(`BlockCommand::Unlink`, `Transfers::queue_copy`), only for a container whose manifest says
`children.replace` and that still names the block, has the stack copy the block and what is in it
into the container (`files::copy_into`), then asks the container's type to put the copy in
the block's place. The copy is all kept on the device before the container is asked, so the
container never names a block that does not exist. Until it names the copy, that is held as any
block being placed (`placing`, and `be_block_graph::Unplaced` for other devices): one it never comes to name is in the trash once the
container is saved, or at once where its type refuses. The host then shows the copy; an editor of
the container never takes part. An editor asks for a reorder with
`Editor::reorder_block(block, parent, from, after)` (`BlockCommand::Reorder`);
it is queued behind any move of the same block still under way
(`Transfers::queue_reorder`) and sent only to a type whose manifest
says `children.reorder`. `files::import_copy`
is the one way a block is copied: Unlink and host-services' `copy-blocks` (a drag with Copy, a
template, a slide) both make one so. The worker collects the tree in the lane, as an export does, so
edits, moves and deletes go on meanwhile; a drag's from the
parent it goes only whole with, Unlink's from the block itself; gives it new ids as an import
does, with what the account cannot view still a link, which the person is told; and answers once
the outbox keeps it, whole or not at all (`Peer::queue_import`), so it works offline as far as this device holds the tree and its listings. A
copy of an artifact alone no longer follows its source (`renumber`), which would write over it. One that takes longer than `COPYING_GRACE` is told until it is made. `be_host_stack::hold` keeps a block open for the host
(settings, the shell's session).

A block being placed counts as held by its parent (`Graph::placing`) until the parent's
references take it in. Should they drop it again while it still names the parent, it reads as
deleted: the mirror notes it (`Graph::take_dropped`) and the worker logs it with what it knows
of the parent (`Shared::log_dropped`), which a host test's failure shows in the app's log.

## Undo

Undo lives in the block's replica, the one place that sees every edit from this
device, whichever editor made it. The host's own edits (`be_host_stack::operate`, which it
makes as `HOST_EDITOR`, setting up a new organization's settings say) are no one's to
undo: the replica keeps no step of them. A type registered with `undo` keeps
`be_block_content::history::History` (`HISTORY_STEPS` deep): steps sent within 750 ms
of the last, by the frame-clock time each relayed frame is stamped with, may
absorb into one, and `be_host_stack::undo`/`redo` send `Change::Undo`/`Redo`. The replica
records an edit at its stamp (`Input::Message::at`), not when it gets to it: edits that wait
as jobs (behind a load, a read or a merge) and land together keep the time apart they were made.
An editor groups a gesture into one step with `FromEditor::Gesture { id, gesture }`
(`ContentProjection::begin_gesture`, then `operate_in`, `commit_gesture`,
`cancel_gesture`; a cancel reverts and leaves no step). Each gesture is named by
an id the editor picks (be-sdk numbers them per editor), and each edit
names the gesture it was made in (`FromEditor::Operate { gesture, .. }`), so
one editor holds several gestures at once (two fingers, two controllers), each
ending on its own; an edit naming none is recorded outside every gesture. An
editor ends its burst with `break_step` (`FromEditor::Break`), so its next edit
starts a step however soon it comes. A text
editor breaks where its core ends a group: at word boundaries (so quick typing
undoes a word at a time), a paste, a caret move, formatting, blur; never for a
peer's edit. A break leaves the editor's open gestures alone, and another
editor's burst. `History` keeps each gesture under `GestureId` (its editor and the
protocol's id), so gestures stay open side by side and each commits or cancels on
its own. It also keeps tentative gestures (`GestureKind::Tentative`, opened by
`Gesture::BeginTentative`, `ContentProjection::begin_tentative`;
projects/be3/guides/type_modules.md, Tentative gestures), whose edits are held until the last
open one ends and then become one step. When the replica ends a gesture itself
(an undo cancels the layer, a replacement or a restart drops what it moved) it
tells its editor `ToEditor::GestureEnded`; `EditorMirror` answers with a cancel
of that gesture, which is what ends it for the host's `Holds` and the replica
alike, drops what the editor makes in it after, and the projection runs
`on_gesture_ended` so the editor stops the gesture. Only a commit already on its
way when the replica ended it crosses that word. An edit the replica drops in an
ended gesture goes unanswered: the replica tells `GestureEnded` after what landed
before it, so the editor's mirror stops showing what it sent in the gesture as it
hears, and lets it go once an answer passes it. An
undo or redo commits open undo groups first and tells their editors
(`ToEditor::GestureEnded` without `cancelled`), so `gesture_open` answers no for
them and the editor's later edits in one are recorded outside it; while a
tentative gesture is open, an undo cancels the whole tentative layer instead and a redo
is refused; the gestures it voided hold nothing after, so another undo or a redo
before their editors end them is an ordinary one. A peer's tentative layer, which the
replica previews (projects/be3/guides/type_modules.md, Peers preview held layers), is never part of a
step: this device's edits are recorded, undone and redone on what it shows without it, and
an undo here never cancels it. The runtime keeps the gestures each link holds open and ends every one when the link goes (its editor closes): an undo group still open is committed and kept as one step, since its edits were written as they were made, and only a tentative gesture is cancelled, so only tentative edits leave no trace. The replica does the same for an editor that detaches without those ends (`Recorder::commit_groups_of`). A session restart keeps open gestures open with what they recorded. A
replica opened again in this one's place (as its block joins its session, say) takes over its steps
(`Replica::carry`, `take_past`) and records none of the edits it is given again: an undo among them
edits what it edited before. Where its content counts positions from elsewhere (`status.positions`),
or the order started over or replaced the content since, the steps would name other text: they are
made anew from the edits given again when the order held none of them, and forgotten otherwise.
Apps call `act(block, block-command::undo)`
and watch a block's `history` with a `blocks.watch`. A session restart (projects/be3/guides/type_modules.md, Peers)
drops every step, since none applies to the reloaded content: `block-history`
says `restarted-at`, and the frame answers an undo with nothing left by saying
"Can't undo past here" with a button that sends `block-command::history` to
show version history at that commit (the shell gets `show-request::history`).
`lost-edits` says edits of the block were lost (its
journal held some this build cannot replay, or the server marked them lost since
the last commit), and which commit they were made on; the frame of an editor the
person opened says so, once for each loss.

A move of blocks between two containers (`be_block_content::BlockMove`: its id, its blocks with the
parent each had, and the containers) is one step to undo, in whichever container the person is. Each
container keeps its part as a step under the move's id: `Transfers` asks for it with `Change::Move`,
and an editor that writes both parts itself, as a canvas does for cards dropped on it from another,
writes each in a group opened by `begin_move`. An undo or redo that comes to such a step edits nothing
and answers `Changed::Moves`, and `Transfers` (which every `block-command::undo` and `redo` goes
through) runs the move backwards or again: the container it goes to steps its part first
(`History::step_move`), then the blocks' parents go, then the other container steps its own. What a
container takes out goes only while it is as the step left it, or shows a block of the move and holds
no other block the step did not bring, as a slide given notes since does (`Undo::step_move`): what was
edited since stays, a copy of what the other container gets back. A
container without a step of it (another replica of it made the move, or one gone since) is
asked for the child change instead, and one that cannot take the block that way, as a canvas, says so.
The move goes whole or not at all: when one of its blocks went elsewhere since, or the container it goes
back to is deleted, nothing changes and the person is told why. The blocks already where it would take
them, as at the redo of an undo so refused, nothing changes either. A container's next undo or redo waits
until the move steps, and what each container's part came to is kept on the device before the other is
asked (`Change::Move::made`), so a crash leaves the blocks in both, never in neither. A container
nothing else has open closes once its part is sealed (`Wanted::change`), as after any child change.
Drawings dragged between canvases without any block are no such move: each canvas has its own step,
so taking them back takes an undo in both.

The files pane shows many containers and undoes what was done in it rather than any block's history
(be-app-file-tree's `History`): its last acts, kept while it is open and never saved. It gives the
frame that undo with `EditorExt::keep_history`. Each act is a list of change ids: `Editor`'s `move_block`,
`reorder_block`, `delete_block`, `place_block` (which also names what is already there, as a copy or a new
block is, so that it can be taken back), `restore_block` and `set_name` each make one and
answer it. `Editor::step_changes` takes such a list back or makes it again, exactly those, whatever was
changed since. `Transfers` remembers what each open editor asked for by its view block (`Asker`), so editors
that share one take back each other's, and what one did that closed, until the last of them closes. No other
steps them.

A list waits for what still changes its blocks (`unsettled`), unless that is out of reach. All of it is
checked before any of it begins (`begin`): that each block is still where it was put, each place among a
container's children still the one given and what it goes after still there, each name still the one set. So
a list goes all or none, and the answer says how it went: `Made`, `Later` (it can go another time, as when
offline) or `Never`, and the person is told why not. The pane asks for one step at a time.
A delete is a `BlockMove` to nowhere, and what appears somewhere (made, copied, restored) is one the other
way round, so taking it back deletes it from there and nowhere else. Folders and workspaces keep no steps, so
what goes back into one goes to its end, then after the one it followed if that is still there.
