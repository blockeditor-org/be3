# An edit is kept whether or not the server answered it

Depends on: none.

An edit sent as the connection drops may be in the server's order or not, and until the block joins
again this device can't tell. Today a seal made meanwhile leaves such an edit out, so a version
command, a restore or a Replace that would lose it is refused. The words a person typed on this
device are theirs whatever a server knows: nothing may be refused for this, and each edit counts
once in the end.

Nor is anything typed after such an edit sealed: the replica holds it back with the edit
(`doubtful`, be-sdk-type-guest's replica.rs), as it was made on it. Found by reading, for step 1 to show
in a test first: a connection that drops as someone types leaves all they type in that block from then
on, for as long as the device is offline, in no commit. It is on the device's disk (`OpenEdits`), but in
formats that are not frozen, so an update that changes them loses it. That is why
projects/be3/plans/one_file_type.md, which changes those of every text, waits for this plan.

The edits are sealed as any made offline, and the commit says which they are (`Commit::unanswered`).
A merge with a side whose order holds them replays them on its base too
(projects/be3/decisions/a_merge_base_replays_the_shared_entries.md). Nothing makes such a commit yet.

1. **A replica seals them offline.** It first stashes the server's order alone, then numbers each
   edit in doubt in this device's own order, one entry an edit, and marks the commit, which holds
   nothing else past its parent. A closed block whose edits were kept is opened and sealed before a
   version command. The layer that shows edits in doubt, `doubtful_through`, the refusals and
   `Open::in_doubt` go, and `Open::went` and `held_joining` if the tests agree. The same goes for a
   restore or Replace whose reload was sent and never answered: it is made on this device all the
   same, and "may not have been changed" goes with the refusals.
2. **An app that closes or goes to the background commits what it holds, with a server gone silent
   too.**
   Depends on: step 1, as until then the seal leaves the edit in doubt out.

   A connection takes up to 25 seconds to find that its server is gone after something was sent
   (`ANSWER_WAIT`, `PONG_WAIT`), and 35 on a quiet line; only then does every open block go on in a
   session of this device's own and seal (`Replicas::disconnected`). An app that closes or is hidden
   before that leaves the edits the server had yet to order in `OpenEdits` and in no commit. So a flush
   whose edits the server has not ordered within a limit of its own takes the connection for gone
   there and then, as the worker does one that closed: each block seals here, and coming back
   reconnects. The limit is in the worker, as the page's (`FLUSH_TIMEOUT`, 5 s) only ends the page's
   wait; it is shorter than what Android leaves a stopped app, which is to be looked up. A flush on a
   connection that answers changes nothing. A hidden tab on the web has the same limit, and a browser
   that ends it sooner leaves what it leaves today.

   Tests: `going_to_the_background_is_done_once_the_device_holds_what_was_edited_whatever_the_server_does`
   holds today that the device has the edit; one beside it holds that a commit does, read with no
   journal and no kept edits. The server had taken the edit, or had not, or takes it late: it counts
   once when back online. Coming back to the foreground at once, with the server well, neither loses
   nor doubles anything.

3. **A server that answers pings and never orders an edit** is taken for gone by nothing today, as what
   changes something is never asked twice. Once an edit in doubt is sealed here and counts once, a
   submission unanswered for a minute may take the connection for gone too. Settle whether a server
   that is only slow is told apart by `Server::caught_up`, as a read is; if not, leave this out and say
   why in guides/blocks/client.md.
   Depends on: step 1.

Tests, on a counter and a text: the edit stalls, then the connection drops, with the server having
taken it, not, or late; the block open or closed; then Finish, a switch to a tree without the block, a
restore, a Replace; online again each edit is there once, on a second device too. Another device
seals or merges first. A crash with several in doubt. The seeded run of faults
(`each_edit_counts_once_wherever_a_network_or_a_process_stops`) with version commands among its
steps. Undo after such a merge. How many merges a flaky connection makes, and their CPU: an edit
every 2 s, a drop every 10 s, before and after.

With it, what the review of the last cures (`CommitStore::resealed`, a seal the server let go of) left:

- `resealed` leaves cases that still fall to `left_from` and may count twice: the seal's commit never
  arrived, it holds unanswered edits, or its `from` is gone too, as after a restart. Set aside as
  `Uncombined` rather than guessed, with a test in which `from` is gone.
- `resume.rs` answers a base this device doesn't hold by failing and trying again on its timer. It
  uses `resealed` too.
- The branch of `number_offline` for a journal that is none begins the journal in a second way beside
  `Refs::begin_journal`: one of them goes.
- An unread seal is dropped before the rejoin, so entries queued behind the next one show briefly
  without the merge. `a_seal_the_server_let_go_of_leaves_its_replica_on_the_next` counts the rejoins.
- The name `resealed` stands beside `Peer::resealed_as` and `Drained::Resealed`, which mean another
  thing, and the comment of `fetch_seal` that it "has no base" is out of date.
