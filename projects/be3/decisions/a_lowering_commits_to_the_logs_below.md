# A lowering commits to the logs below

A record signed on another log's authority (`Authority::Organization`, or the last link of an
`Authority::Inherited` chain) names a head of that log, and its signer's right is read as of that
head. The server takes such a record only at the head now, but one colluding with a manager
revoked since, or with whoever stole a key retired since, could append one naming a head from
before. No signed time orders a record below against an entry above.

So an entry that lowers anyone or retires a key commits, in its signed `Entry::below`, to each
block whose log holds a record a lowered or retired account signed on its log's authority, with
an entry of that log at or after their last such record (`be_block_keys::Below`). A device takes
a record naming a head before such an entry only if the entry commits to the record's own log at
the record or after it (`be_block_keys::answer`, `Asked::after`). The server refuses a lowering
or retirement that leaves out a log it must commit to, or commits to one before the lowered
account's last record there (`ErrorCode::BelowMoved`); a device asks what to commit to
(`Query::Below`, `Query::RecoveryKey`'s `SignedLog::below` for retirements) and signs it. Asking
reserves the lowering: until it lands, or for `RESERVATION`, the server refuses a record an
account it lowers signs below on that log's authority, whoever asked (an account asking about
its own revocation must not take the hold over), so the account being lowered
cannot starve its own lowering by appending below between the asking and the write. A device
whose lowering is refused as `BelowMoved` all the same (the reservation lapsed) asks and signs
again, at most `BELOW_TRIES` times (projects/be3/guides/blocks/keys.md, "Commitments below").

## Why

- With an honest server nothing honest lapses: every record a lowered signer made before the
  lowering lies at or before the head it commits to.
- A colluding server cannot place a new record below the committed head: the lowerer's or
  retirer's signature fixes it, and the record's own log chains its entries by hash.
- A server that answers too little (leaves a log out, or names a head before the signer's last
  record) only has honest records refused: it fails closed, a denial of service it could do
  anyway.
- `answer` stays a function of the logs as served, with no level history in the log below
  changed after the fact, so the as-of cache (`CheckedAsOf`) and kept state stand.

The costs, accepted: a lowering or retirement carries 48 bytes per block below where the account
signed on its authority (an organization-wide demotion of a busy administrator may list many
blocks, all in one entry), and a reader below sees, on the lowering kept whole on its path,
which blocks those are and their heads. The device lowering someone must be online, as any
append must; offline it signs again against the heads it is told on reconnecting. A plain list
is enough now; if an organization-wide demotion's list grows large, the way out is a Merkle
root of the list in the entry, with the inclusion proof for the reader's own block served on its
path.

A link before the last on an `Authority::Inherited` chain is not covered: a block moved out
from under an ancestor, then a still-holding manager of the ancestor naming an old head of the
moved block, is still accepted (projects/be3/guides/blocks/keys.md, "Accepted limits", "Stale links between").
A parent record moving a block out could commit to the heads below it the same way.

## Rejected

- **Retrying a lowering until the logs below hold still**, without a reservation. A manager
  being revoked, still holding Manage, appends below between each asking and each write, and
  every try is refused: a script keeps them unrevoked with an honest server.

- **Refusing a record once anything after its named head lowered its signer.** Honest grants
  lapse on every revocation or phrase change even with an honest server (a new phrase would
  void every grant the account ever made below), and since a refused record refuses its whole
  log, it would need a lapse in the log below's level history after the fact, which breaks
  `holds` and `outdates`, kept state and the as-of cache. Re-signing as a mitigation needs the
  revoker online with Manage over everything below.
- **Registering each record below in the log above** (the record names an entry above that
  commits to it). Exact, but it grows the organization's log with every record an administrator
  signs anywhere and a block's log with every grant below it, contends on the upper heads, and
  tells readers above how much happens below.
- **Ordering a retirement by a retirement in the record's own log after it.** It covers
  retirements alone, and only in the logs the server lists for the new phrase.
