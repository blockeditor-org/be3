# Unsealed edits survive an update

Set aside by the user until block types are frozen (projects/be3/plans/freezing_block_types.md).

An update that changes a format a block's journal is written in drops the edits no seal holds yet, on
the server and on a device that was offline: a seal comes 30 seconds after the last edit
(`QUIET_INTERVAL`), and at the latest five minutes after the first (`COMMIT_INTERVAL`,
be-sdk-type-guest's replica.rs). A field added to a frozen type is such a change.

1. **Edits name fields by id**, those of `schema.lock`, in place of their place in the source: in
   `Change`, `Place`, an inserted object's fields, `RemoveIf`'s expected values and the session state.
2. **`Edit`, `Submitted` and `BaseState` are frozen**, and what is said of the journal in
   projects/be3/guides/frozen_formats.md with them.
   Depends on: step 1.
3. **A journal is accepted by whether this build reads its formats.** The tag is a hash, which cannot
   say so, and the server refuses submissions under another tag while a journal holds anything
   (be-server's journal.rs). This replaces projects/be3/decisions/a_journal_is_tagged_by_its_formats.md.
   Depends on: step 2.
