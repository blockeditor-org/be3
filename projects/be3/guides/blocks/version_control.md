# Version control

Part of the block stack (projects/be3/guides/the_new_block_stack.md). Version control is two
content types and a set of peer-side operations, not a store of its own:
history is be-block-store objects and be-block-commit commits. The model is
Jujutsu's: the working copy is a commit, a change keeps its identity when
rewritten, conflicts are data, and every operation can be undone.

## The pieces

- A **repository** (`be_block_repository::Repository`) holds branch heads, an optional
  upstream repository in the same organization, and the operation log. It
  keeps its history alive with `Peer::hold` (`HoldObjects`, `Hold::Lasting`), whatever its own
  commits' retention does.
- A **snapshot** is a `Commit` of kind `Snapshot(description)` whose manifest is
  a `be_block_vcs::Tree`: one entry per block of the versioned subtree, keyed by
  local id (type, parent, metadata, references, content manifest), plus the
  tree's unresolved conflicts. Entries reuse the blocks' own manifests, so an
  unchanged block stores nothing new and a checkout publishes a first commit
  without downloading it.
- A **change** is the line of snapshots sharing a `ChangeId`
  (`Commit::change`); rewriting keeps the change id and makes a new commit id.
  A commit with none is its own change (`Commit::change_id`).
- A **checkout** (`be_block_repository::Checkout`) is the parent of a working tree of
  ordinary blocks, edited by every editor and session as usual. Sharing the
  checkout block is working together; two checkouts are working apart. It
  records its repository, the branch it shows, the working change of each branch gone to in it
  (`changes`, a snapshot by branch name), root, each block's head
  at the shown branch's change (so status compares against the mirror, not a download), and
  views of conflicts. There is no staging area: edits are the shown branch's working change,
  every operation first snapshots it, and `Finish` describes it, moves the
  branch by compare-and-swap and starts a new empty change.
- **A change stays on its branch** (projects/be3/decisions/a_change_stays_on_its_branch.md). A
  switch seals the working change where it is and writes the other branch's own into the blocks,
  or its newest version where that has none or an empty one: nothing is merged. A branch that
  moved meanwhile is shown as it was left, and is behind (`VersionStatus::behind`) until
  `Update`. A new branch takes the change along. Undoing a step acts on the branch its change is
  on, shown or not. A change whose branch is gone (its making was undone) stays listed with no
  version (`VersionBranch::head`): `Finish` makes the branch again, `Discard` lets go of it. Two
  devices that rewrote one branch's change apart keep both, the other's under a name no branch may
  have, such as `main (1a2b3c4d)` (`be_block_repository::apart`), until sealing the branch's finds
  that it holds the same. `Finish` refuses there until it is put on a branch.
- **Writing the blocks can stop anywhere** (be-host-stack/src/version/writing.rs). A command that
  shows another change first reads what it needs, then saves that in the checkout, with the changes
  its blocks may still read as (`Written::over`), then writes them block by block, then takes these
  off. Until then (`Checkout::unwritten`) nothing is snapshotted and the status stays as it was. The
  next command finishes the writing first, and so does a stack that shows the checkout
  (`Versions::refresh`): the one that last wrote it once all it sent is through, another after some
  seconds, or at once with no server to hear from the first. A writer that finds another turn
  (`Written::turn`) stops, and has the blocks written once more, as one that fails after it does.
  What a block was last written as is told by its history, so writing it twice, here and on another
  device, changes nothing, and what someone typed since is brought over and counts as a change of
  the branch now shown; a block that branch lacks, or no longer lists, is listed at the root then,
  as one added, with what is in it. That holds too where the edit comes after the writing:
  `Checkout::clean` keeps the head of each block taken out, and one with another since (`strays`) is
  listed. Where two devices apart each showed another change (`Written::turn`), or one did and the
  other sealed edits or finished the writing before, the blocks are a mix of both: merging the
  checkout has them written again, as the branch of the one that moved, or of the device that merges
  if both did.
- **What a branch lacks lies beside it.** A block the change shown lacks is put under the checkout,
  outside its root, where the versions of a clash lie too: whoever may see the checkout may see it,
  and it comes back as the block it was when a branch that has it is shown. It is no part of a
  snapshot, which starts at the root. Nothing shows it (`Graph::is_put_by`): the files list what a
  checkout names, and searches and Recently Deleted leave it out. Deleting the checkout takes it
  along.
- **A command changes a checkout only as it read it** (`change_as_read`): where another device
  has it show or keep another change by then, it is refused and says so, with nothing lost.
- **Conflicts are data.** `be_block_vcs::merge` records each conflict in the
  merged tree with each side's entry and carries existing ones until resolved.
  Bringing changes in and combining a branch (a second parent, of what is saved on it) never
  refuse and never leave anything in progress. `Tree::resolve` is an ordinary rewrite.
- **The operation log** (`Repository::operations`, the latest
  `OPERATION_LIMIT`) records each operation's action, checkout and before/after
  views. Undo is an operation: it puts back branches that have not moved since
  and reverts the working change by a three-way merge, so later edits stay.
  Undoing an undo redoes.

## Scopes and local ids

Content stores the ids of the blocks it names, and those have to mean the same in every checkout, so
they are *local* ids. A block copied into a checkout is created as `masked(local,
scope_mask(checkout))` with the `LOCAL_ID` metadata key; a block created in or adopted into a
checkout keeps its own id as its local id. The host translates every block id crossing the app
protocol for an instance inside a checkout (`Serving`, over the `BlockIds` of what crosses, in
`be-sdk-app-host/src/calls.rs`; a clip item's ids are its `refs` whatever its format,
projects/be3/guides/beui/platforms.md), and the peer resolves published references the same way
(`Peer::set_resolver`), so neither content nor editors know about checkouts. A child change or a
part of a move the host asks of a container's type names the blocks by their local ids
(`Graph::localize`), as do the moves its history keeps, whose real blocks an undo there answers
(`Graph::globalize`). Resolution looks in the instance's checkout first and falls back to the block
with that id, so references out of the tree work.

## Operations

`projects/be3/crates/be-host-stack/src/version.rs` runs them in the worker: adopt, save (finish),
checkout, switch, branch, combine, bring in (`be_block_vcs::merge` over the trees, then
`Replicas::merge` for blocks both sides changed, which is each type's `Merge::merge3` or, for a type
that merges by parts, its `MergeParts` (projects/be3/guides/type_modules.md, "Merging by parts"),
leaving `before`, `yours` and `incoming` copies of a conflicted block under the checkout), resolve,
undo, fork, pull and push. It answers a `blocks.watch` of the `version` subject with each shown
repository's and checkout's `version-status`, recomputed when the mirror changes, and holds followed
checkouts' trees in the mirror (`Query::Subtree` under `Owner::Version`), re-listing before each
operation so every head is current. The statuses, computed in the worker's loop, and the commands,
run in its lane (projects/be3/guides/blocks/host.md), share one cache of the trees and commits
either read or wrote (`version::Objects`), so neither reads again what the other holds; it keeps the
`TREES_KEPT` trees and `COMMITS_KEPT` commits used last. Edits go on while a command runs, so a
block it writes may have moved since it read it: the write merges with what the block moved to
(`merge_over`), from the two heads' common ancestor found within `MERGE_BASE_DEPTH` levels of each
(`Peer::merge_base`, which fetches only the commits it reaches, a level of both sides in one round
of requests), or else from the head the command read, as when a side reaches a commit retention
thinned away, which is not taken for a root.

Offline, every operation runs against the device's store. A command reads and
writes each block over the newest head this device holds (`Peer::held_head`;
`head_here`, and `scan` for the tree), its writes wait in the outbox
(`Saved::Kept`), as do the blocks it makes (listed through `Graph::made` until
the drain sends them) and the holds on its snapshots' commits and trees
(`Op::Hold`). A branch another device moved meanwhile reaches the drain as the
repository's divergence, which merges through `Repository::merge_in`: their
commit stays at the branch's name and this device's is kept beside it
(`be_block_repository::apart`), so a checkout still on the branch is told
to bring in the newer changes, as when the server refuses the move online.

A checkout replaces content someone has open through the replica's reconcile
on `head-moved` (a head the block's followed tree read names, `Replicas::heard_head`,
which the replica takes as news unless it published or had it); the worker calls
`head-moved` for what it publishes itself (`Replicas::moved_here`).

## Not built yet

- A snapshot takes each block's head after this peer seals the sessions it
  holds the lease of, so edits the server ordered but another peer has not
  sealed are left out; a seal barrier would fix that.
- Conflicts resolve a block at a time by taking one side; the three sides are
  linked, not shown side by side.
- A repository never lets go of history until it is collected itself; freeing
  a branch needs the server to count holds per object.
- An upstream must be in the same organization: across organizations the keys
  differ and a pull would reseal every object. Reading a repository needs the
  data keys of every block it snapshotted, since trees reuse their manifests.
- Moving a block into or out of a checkout keeps the ids its content stores, so
  what they name changes with the scope it lands in.
