# A forked log is held, not shown

When a device catches the server lying about a block's signed log (it cut or rewrote a log
the device already verified, showed this account's devices two logs, or answered a proof
that does not check), it keeps the verdict and holds that block's log for good
(`Peer::log_held`; projects/be3/guides/blocks/keys.md, "Forks"). It treats the server as unreachable for
that log: what it appends waits in its outbox unsent, reads answer what it kept, pushes and
redactions are let go. Nothing is shown to the person. Detection stays as it was.

A fork against a head another account signed is kept as the verdict but holds nothing
(`LogFork::holds`): any member can sign a head that never was, so holding on it would let
one member freeze a block for everyone they share a session or commit with. A verdict that
holds takes the place of one that does not.

## Why

- A verdict that holds cannot be caused by anyone but the server: it rests on a head the
  server served this device, a head this account's own key signed, or a proof that really
  does not check. No person can judge it better than the check that made it, so a warning
  only asks them to choose between ignoring it and being stuck, and Dismiss chose ignoring.
- Writing on a rewritten log is the harm to the log: the order and history this device
  writes into would be one the server chose, which other devices may never see. Holding the
  writes keeps this device's entries off that history, and keeps them: nothing written here
  is lost, it only waits. It does not stop the server showing a branch the block's content
  commits, which still go out under the same keys.
- A server caught misbehaving is no more trustworthy for that log than one that is down, so
  it is handled the same way, with one rule rather than a state the person must act on.

## Rejected

- **A warning bar with Details and Dismiss** (`BlockInfo::log_doubt`, `LogDoubtBar`),
  writing still allowed: the person could do nothing useful with it, and writing on went on
  regardless.
- **Accepting the server's new log silently**: what this device verified and what it writes
  would go to whatever branch the server chose.
- **Treating the whole server as unreachable**: a verdict is about one log, and it is kept
  for good, so it would lock the account out of everything for one block.

## Costs

- A held log stays held: its entries wait for ever and the device sees nothing newer on it.
  A server restored from a backup older than what devices verified holds every log it rolled
  back, on every device that saw it. Getting a block back means a device with no verdict on
  it (a fresh one), or a future way to move its content to a new block.
- Nothing says why: chat shows a held message as sending for good (projects/be3/guides/chat.md), other
  apps that write to a log show nothing. Held entries are left out of what the outbox counts
  as waiting (`PendingCounts::held`), so they never keep the device from being in step or
  wake a drain.
- A member who signs a made-up head leaves only a verdict that holds nothing, which a later
  one that holds replaces.
- A server that shows two different accounts two logs is never held for it: neither can tell
  the other's head from a member's lie. Only this account's own devices comparing heads, or
  this device's own view of the log, catch a fork that holds.
