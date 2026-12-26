# Edits reach the disk in groups

An edit goes to the block's other replicas and to the server as it is made. It reaches this
device's disk within two seconds, with whatever else changed meanwhile, in one commit
(`WRITTEN_AFTER` in be-host-stack's worker.rs, `SqliteRefs` in be-block-client). The rows that may
wait are held in memory (`Table::waits`). A write of any other row, going to the background, a
flush and a stop write them at once.

## Why

- A commit is one to three syncs of the disk, each 5 to 20 ms on a phone. Written as they came,
  161 words typed made 1,647 commits and 4,955 syncs, which the frames and the edits themselves
  waited behind.
- A crash loses at most two seconds of what was typed offline. What was typed online the server
  has.
- Every commit takes all that waits, oldest state included, so the disk always holds a state the
  device was in and nothing has to be repaired. What a crash took of edits the server holds is
  handled by how edits are numbered (projects/be3/guides/blocks/host.md, "Opening again").
- One place decides: no call says how durable it wants to be, beyond what its table is.

## Rejected

- A sync for each edit: durability nobody asked for at the cost of every keystroke.
- Holding a transaction open: another connection's or a "now" write would wait for it or end it,
  and a failure would take rows whose callers were told they were kept.
- Relying on write-ahead logging: in wasm there is no shared memory for it, so the stack's
  database uses a rollback journal, and it would lower the cost of a commit, not their number.
- Sending an edit only once it is written: it makes every other person wait for this disk.
- A longer wait: what it saves past two seconds is small, as a group's cost hardly depends on
  its size, and a crash takes more.
