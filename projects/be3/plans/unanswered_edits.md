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

1. **The outbox asks the order first.** Before it merges a commit with unanswered edits, the drain
   reads the block's journal from the server (one read more, for such a block only), so it knows
   whether the order took them. One that arrives after the merge must be passed over by everyone:
   the base the order starts from names the replica's origin through those edits
   (`BaseState::origins`). Where another device's seal trimmed the entries, this device's own copy is
   replayed, kept with the waiting commit as `InJournals::numbered` is. Where that is gone too, what
   waits is set aside and told, as today (`Aside::Uncombined`). `Base::replay`'s module passes over a
   late copy as every replica does (`Replica::holds_already`).
2. **A replica seals them offline.** Depends on: step 1. It first stashes the server's order alone,
   then numbers each edit in doubt in this device's own order, one entry an edit, and marks the
   commit. A closed block whose edits were kept is opened and sealed before a version command. The
   layer that shows edits in doubt, `doubtful_through`, the refusals and `Open::in_doubt` go, and
   `Open::went` and `held_joining` if the tests agree.

Tests, on a counter and a text: the edit stalls, then the connection drops, with the server having
taken it, not, or late; the block open or closed; then Finish, a switch to a tree without the block, a
restore, a Replace; online again each edit is there once, on a second device too. Another device
seals or merges first. A crash with several in doubt. The seeded run of faults
(`each_edit_counts_once_wherever_a_network_or_a_process_stops`) with version commands among its
steps. Undo after such a merge. How many merges a flaky connection makes, and their CPU: an edit
every 2 s, a drop every 10 s, before and after.
