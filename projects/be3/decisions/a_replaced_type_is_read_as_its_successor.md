# A replaced frozen type is read as its successor

Decided in January 2027: what is frozen stays frozen. A frozen type that no addition can mend is replaced
by a new type, which decodes the old one's commits as they are read. Nobody is asked, nothing is
rewritten for its own sake, and the next edit of a block saves it in the new form, under the same id of
the block. Blocks of types that are not frozen are not carried over.

Not built yet: projects/be3/plans/replacing_a_frozen_type.md.

## Why

- Devices offline, old revisions and `.block` files hold the old form for as long as they exist, so a
  decoder is needed for good whatever else is done. With it nothing else is.
- Versions of both forms decode to one kind of content, so they merge as any do.
- There is no state between, and a block its reader may not edit opens too.

## Rejected

- **Thawing a type and freezing it again**, as was done in November 2026: real software has to be able to
  replace a format.
- **Offering a migration to the person.** It asks them about a thing that is not theirs, and blocks nobody
  migrates, or nobody present may edit, need the decoder all the same.
- **Migrating every block at the update.** It writes a commit to each block of each account, needs Edit and
  a key for each, and races with the other devices doing the same.
- **A new block for each old one**: what names the old one stops finding it
  (projects/be3/decisions/the_same_id_is_the_same_file.md).
- **Changing the type in the server's row.** Each commit's manifest already says its form, and history holds
  both.
