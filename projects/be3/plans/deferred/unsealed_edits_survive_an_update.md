# Unsealed edits survive an update

Set aside by the user until block types are frozen (projects/be3/plans/freezing_block_types.md).

An update that changes a format a block's journal is written in drops the edits no seal holds yet, on
the server and on a device that was offline: a seal comes 30 seconds after the last edit
(`QUIET_INTERVAL`), and at the latest five minutes after the first (`COMMIT_INTERVAL`,
be-sdk-type-guest's replica.rs). A field added to a frozen type is such a change. Going to the
background and closing seal first what the server has ordered, or offline everything
(`be_host_stack::backgrounded`), so what is left to lose is:

- the edits the server had yet to order as the app closed or went to the background: those of its
  last round trip, or all since the server went silent;
- the edits this device made in a session another device holds the lease of, until that one seals;
- those of a block whose seal fails: its merge does, or the server refuses it;
- those of an app killed or crashed, or a computer that lost its power.

1. **Edits name fields by id**, those of `schema.lock`, in place of their place in the source: in
   `Change`, `Place`, an inserted object's fields, `RemoveIf`'s expected values and the session state.
2. **`Edit`, `Submitted` and `BaseState` are frozen**, and what is said of the journal in
   projects/be3/guides/frozen_formats.md with them.
   Depends on: step 1.
3. **A journal is accepted by whether this build reads its formats.** The tag is a hash, which cannot
   say so, and the server refuses submissions under another tag while a journal holds anything
   (be-server's journal.rs). This replaces projects/be3/decisions/a_journal_is_tagged_by_its_formats.md.
   Depends on: step 2.

## An edit made inside others' unsealed text

Not from an update, but lost for the same reason: what no seal holds yet is in no commit. An edit is
kept with the commit its positions are counted from (`OpenEdits::positions`), and given again after a
stop it is carried from that commit. One typed inside text others added since, not yet numbered when its
device stopped, and given again after the order restarted, names what the device can no longer read: it
is dropped, and its editor is told so (`STALE_EDIT` in be-sdk-type-guest's replica.rs;
`edits_kept_across_a_stop_land_where_they_were_made_though_the_order_restarted_since` has the case).
Either closes it:

- the device keeps, with such an edit, the text around the place it was made, and finds that again;
- the device keeps the content the edit was made on until the edit is numbered.

So is an edit typed beside sealed text, when one the device typed there before was numbered and never
sealed: its anchor is found, but `Sequence::can_insert` (be-lib-sequence) takes only the client's next
offset. Carrying an insert by its anchor alone would save it.
