# A forked log is held, not shown

When a device catches the server lying about a block's signed log (it cut or rewrote a log
the device already verified, showed two devices two logs, or answered a proof that does not
check), it keeps the verdict and holds that block's log for good (`Peer::log_held`;
guides/blocks/keys.md, "Forks"). It treats the server as unreachable for that log: what it
appends waits in its outbox unsent, reads answer what it kept, pushes are let go. Nothing is
shown to the person. Detection stays as it was.

## Why

- A verdict cannot be faked: a `Forked` one needs two heads signed by keys the device
  verified, a `Misbehaved` one a proof that really does not check. No person can judge it
  better than the check that made it, so a warning only asks them to choose between
  ignoring it and being stuck, and Dismiss chose ignoring.
- Writing on a rewritten log is the harm: the server could show what this device writes to
  a branch it keeps for whoever it likes (a revoked member, say). Holding the writes closes
  that without asking anyone, and keeps them: nothing written here is lost, it only waits.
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
- Nothing tells the person why a block's messages stopped arriving or sending, beyond what
  waits in the outbox.
