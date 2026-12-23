# A merge is a seal

Decided: the lease holder's merge of another head publishes as its seals do. The journal starts
from the merge in the transaction that moves the head, and every replica hears it from the
server as it hears a seal, then reads the merge's content where it holds less.

Before, the merge moved the head and a reload that named it was then numbered as an entry of
the order. Between the two the head held edits the journal still had. A holder that lost its
connection or stopped there left whoever opened next to count them twice, and one that lost its
reload waited on it for good.

What follows from it:

- **A replacement numbered after what the merge holds wins outright.** What the merge brought
  in stays in history, as a parent of the replacement's seal.
- **A merge starts a new run of the order** (`Run::number`), as a restart does. No entry brings a
  merged head in, so of two seals the later run's, or in one run the later number's, holds all the
  other does. For that the server refuses a seal that lacks an entry numbered before the last merge
  landed (`block_journals.run_starts`).
- **A merge is not marked with `sealed_through`.** The mark says a commit holds just what the
  order made through its number, and a merge holds a head too. The stash of the holder's
  unsealed edits under it is marked.
- **A seal the journal cannot take is refused,** not published without its trim. The holder
  merges the newest head, or tries again once it heard what the order holds.
- **An order has a name** (`Run::order`), new each time it starts over without entries it could
  not read, so its runs claim none of them. The name goes wherever the number does, so nothing
  that hears of a seal has to guess whose numbers it counts.
- **So has each order a device numbers offline**, which a seal of it says in place of the server's
  (`SealedThrough::offline`): the next time it is offline it gives the same numbers to other edits.
- **A server restored from a backup** gives every journal it holds another name, as it numbers again
  what a device away may hold a seal of. Such a device's seal is merged as a head: edits both it
  and the backup's journal hold can count twice in that merge, and none is lost.
- **A replica that cannot follow opens again** (`host.rejoin`): one that hears of a seal it cannot
  place, or gave up on something the journal names, joins again and opens on the journal as the
  server holds it, as after a lost connection.
- **The server tells what the journal starts from, not the head.** Under a merge that is the
  seal it brought in, which holds what the order numbered and nothing else.
- **A merge made offline over edits this device numbered** starts the server's journal from the
  stash that holds only what the server numbered.

## Rejected

- **Numbering the reload inside the publish.** The server would number the reload in the
  publish's transaction, so no crash falls between them. But the reload's payload is sealed and
  names the merge, whose id is not known until the host seals it and changes when the outbox
  seals it again, restamps it or merges it on the way out. Offline the reload needs one number
  on the device and another as the outbox drains, and its own `base` counts the device's order.
  It also needs a second way to number entries, on the server and in the device's journal, and
  a rule by which retention keeps the commit it names.
- **Sending the lost reload again on opening.** Whoever opens cannot tell a reload that was lost
  from one still on its way, and until it lands the edits count twice.
