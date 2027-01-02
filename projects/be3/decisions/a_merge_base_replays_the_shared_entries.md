# A merge's base replays the entries both sides hold

Decided: a merge starts from a commit both sides hold, with the numbered entries both hold past
it replayed on it by the type module (`MergeBase::Replayed`). Two seals of one order may be made
on different commits, so no commit need hold just what both sides do: one taken by number alone
may lack an edit both hold, or hold fewer entries than both do, and what it lacks counts twice in
the merge.

- **The commit, A,** is the nearest one in both histories by their parents. A merge counts as in
  a history that holds all it merged (`Reached::merge`), since two devices may make one merge as
  two commits. A seal does not count as held for its number, nor a stash for the seal that keeps
  it: the seal's content is without it.
- **The entries** are those past what A holds (`Commit::ordered`) through the lower of the two
  sides' counts, a count being the run and then the number (`Ordered::count`).
- **Where one commit holds just that** (A and the entries), it is the base and nothing is
  replayed: as when a side is a seal the other holds all of. A seal the server let go of before
  the device could read it is made again: what it goes on from, with the entries it sealed
  (`CommitStore::without_content`). Where that is gone too, or the commit never arrived, sealed no
  entries or holds an unanswered edit, nothing tells what it held, and nothing is merged.
- **Where the device lacks them,** they are of other formats, or they do not replay, nothing is
  merged, as A alone for the base could count an edit twice. The commits that wait in the outbox
  are set aside among the unsent edits with a reason of their own (`Aside::Uncombined`). Where
  none waits, what the replica holds is in the server's journal, and stays there: the replica says
  so once and neither merges nor seals until the order goes on or the head moves
  (`Resume::Uncombined`), and another device that holds the lease can still save it. Until one
  does, the journal is not trimmed. While no module serves the type, nothing is set aside.
- **An edit the server was sent and never answered** may be in the order and in a commit that
  does not count it. The commit says so (`Commit::unanswered`: how far it holds the edits of which
  replica's origin), and what goes on from it does, until a seal of the run its merge started. A
  merge with a side that counts more of the order replays those of its further entries too
  (`SharedEntries::unanswered`): in the base, the edit counts once, and one the order does not hold
  is the commit's own. Those A itself holds unanswered are not replayed on it. A build that does
  not know the field refuses the commit, as it would count the edit twice in silence.
- **Where a seal trimmed those entries**, the state that seal left with the server's journal says how
  far it holds the origin's edits (`BaseState::origins`), so the server is asked for the journal, for
  such a merge only (`Peer::server_journal`). The base is then the commit of the side that marks them
  which holds A and just those the order took past it, or, where none does, such a commit with the
  other edits merged into it, each told by the commit that adds it
  (`CommitStore::unanswered_past`, `replicas::with_edits`): a commit that marks edits holds nothing
  else past its parent, and a session's merge what it merged. Where they conflict, or the state no
  longer names an origin, what waits is set aside (`Aside::Uncombined`).
- **A replacement** (`Entry::Reload` naming what it replaced) may be made on a later head than the
  order goes on from, so what the order holds past it holds that head too. A merge with a side that
  holds the replacement neither by the order's count nor as an unanswered edit starts from what the
  replacement's commit and that side share (`replicas::Order::replaced`), which is no older than the
  head the replacement was made on, where the server had it. Each commit under it says what it
  holds: the order by itself, then each of its maker's edits still on their way by itself, marked as
  unanswered, then those not sent yet (`Replica::holding`).
- **Where the server thinned away what links the two sides,** the base is the newest head the
  waiting side went on from (`Peer::left_head`), whichever side waits here.
- **Restoring what was set aside** sends the same commits again. Unless the entries came back, or
  the build that reads them did, they are set aside again, so the person is told that restoring
  may not help.

## Why only the last run both sides hold matters, and what is not true of it

Say both sides hold seals of run r of one order, and of no later run both.

1. *Each seal of r has the commit r starts on in its history by parents.* A run starts in one of
   three ways (be-sdk-type-guest's replica.rs), and each makes that commit the replica's head:
   a restart entry (`reloaded`, `replay_restart`; one a later seal superseded finds the replica
   on that seal, which goes on from the restart's commit), a merge (`AfterPublish::Merged`, or
   its content read as it is heard, `take_heard_seal`), and the last replica out letting go
   (`release`), whose journal the next replica opens on.
2. *So A is that commit or goes on from it.* It is in both histories, and A is the nearest.
3. *What was numbered before r began is in A, or numbered past A's count.* The server refuses a
   seal of r that lacks an entry numbered before the merge that began it landed
   (`block_journals.run_starts`), and takes a letting go only with nothing numbered past the
   journal's base (`behind` in be-server's journal.rs). So no earlier run has to be looked at to
   find A, and the counts compare: a side in a later run holds all an earlier run numbered.

It does **not** follow that the entries of r are the only ones to replay:

- A restart is made on a seal through T and numbered S. The commit it names, on which r starts,
  holds nothing in (T, S], which the run before numbered and every replica carries over
  (projects/be3/decisions/a_restart_carries_what_was_numbered_after_its_seal.md). With A that commit,
  the replay starts at T + 1 and goes through the restart itself, as opening on a journal from
  an earlier seal does.
- A merge may land holding the order through T with entries numbered through T' by then. Those
  in (T, T'] are of the run before and the merge lacks them.

Numbers go on across both, so "past what A holds, by number" takes them in. They start again at
0 only when the last replica lets go, and then nothing is left out: the commit it goes on holds
all the order had. But one number then names two entries, so the entries a device keeps for a
seal are kept by that seal, not by their number alone.

So counts compare by number, whatever runs the two sides are in, and the replay crosses
restarts (`replay_restart`, as opening on a journal from an earlier seal does). It never crosses
a merge both sides hold: A is that merge or later.

## What replaying needs

The entries: a seal trims the device's journal of those it holds, so they stay with the newest
commit that waits in the outbox (`InJournals::numbered`) and go with it. With none waiting, the
device's side is in the server's history, and A is no older than it.

The state: an entry is applied under the session state it was made under, which no commit holds.
A device keeps one with the base the entries go on from; a restart entry carries its own. A may be
later than that base (a stash both sides hold), so the entries A holds are replayed on the base's
own commit first, and the state they leave is taken on A's content.

The host asks the type module for it (`replicas::replay`) and keeps the answer as a commit of this
device's own (`Peer::merge_base_of`), an ordinary base for the merge a replica makes and the one
the host makes for a closed block.

Tests in be-block-type-host: `each_edit_counts_once_where_two_seals_of_one_run_meet` and
`a_seal_that_cannot_be_combined_is_set_aside_not_counted_twice`,
`an_edit_numbered_between_a_seal_and_its_restart_counts_once` and
`an_edit_numbered_as_a_merge_landed_without_it_counts_once` (which passes without the replay).

## Rejected

- Asking the server for entries both sides count and the device lacks: its journal starts at or
  past what its head holds, and what both sides hold is no more than that.
- Keeping each seal's or stash's session state with it on the device: replaying from the base
  gives it, and one more record would have to be kept, trimmed and let go.
- The seal of one side that the other holds by number, as the base: it may go on from an older
  commit than both sides hold.
- Falling back to A alone when the entries are missing: what both sides numbered past it counts
  twice, silently.
- Letting a run begin only on a commit that holds everything numbered so far, so that the last
  shared run's entries were all there is to replay: the server numbers every participant's
  submissions, so while others write, each seal through S or merge through T' may be short
  again, without end. A restart that never comes lets the session state grow until the block
  wedges, which is why a restart does not wait
  (projects/be3/decisions/a_restart_carries_what_was_numbered_after_its_seal.md). It would take a pause: the server
  holding everyone's submissions while the holder uploads, with rules for a lease lost
  meanwhile, and one slow device then stalls the rest. A may still be a stash within a run, so
  the state at A would be needed all the same.
