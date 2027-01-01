# An edit is kept whether or not the server answered it

Depends on: none.

An edit sent as the connection drops may be in the server's order or not, and until the block joins
again this device can't tell. Today a seal made meanwhile leaves such an edit out, so a version
command, a restore or a Replace that would lose it is refused. The words a person typed on this
device are theirs whatever a server knows: nothing may be refused for this, and each edit counts
once in the end.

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
