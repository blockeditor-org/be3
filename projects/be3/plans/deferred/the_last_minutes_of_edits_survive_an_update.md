# The last minutes of edits survive an update

Depends on: projects/be3/plans/unanswered_edits.md, without which more than minutes may be lost.

Set aside until the user picks it up; that block types are frozen does not start it. It is not about
offline work as such: an offline device commits as an online one does, 30 seconds after the last edit
(`QUIET_INTERVAL`) and at the latest five minutes after the first (`COMMIT_INTERVAL`, be-sdk-type-guest's
replica.rs), and every later build reads the commits of a frozen type.

What no commit holds yet is in the formats edits are written in, which are not frozen. An update that
changes them (a field added to a type is such a change) drops it. Once the plan above is done, that is:

- the edits of an app killed or crashed, or of a computer that lost its power, since the last commit,
  where the next start is of the new build;
- the edits this device made in a session another device holds the lease of, until that one seals;
- those of a block whose seal fails: its merge does, or the server refuses it.

The user weighed freezing these formats in January 2027 and left them unfrozen: every later change of
how edits work would have to keep to them, for so little.

1. **Edits name fields by id**, those of `schema.lock`, in place of their place in the source: in
   `Change`, `Place`, an inserted object's fields, `RemoveIf`'s expected values and the session state.
2. **`Edit`, `Submitted` and `BaseState` are frozen**, and what is said of the journal in
   projects/be3/guides/frozen_formats.md with them.
   Depends on: step 1.
3. **A journal is accepted by whether this build reads its formats.** The tag is a hash, which cannot
   say so, and the server refuses submissions under another tag while a journal holds anything
   (be-server's journal.rs). This replaces projects/be3/decisions/a_journal_is_tagged_by_its_formats.md.
   Depends on: step 2.
